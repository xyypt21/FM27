//! 读取 FM27 中人类经理执教的俱乐部 UID。
//!
//! 只做定向读取：从上游给出的训练经理静态位置出发，读训练经理的经理列表、
//! 列表里每个 keeper 指向的俱乐部对象，再读俱乐部对象开头的 UID。
//! 不扫描俱乐部总表、球员总表或插件内存，也不写任何内存。

#![cfg(windows)]

use std::process::ExitCode;

use fmlibre_core::{ArraySource, Manager, Session, find_game};
use fmlibre_mem::{Process, is_user_pointer};

/// 训练经理最多为多少名人类经理保存记录；超出的列表按异常处理。
const MOST_MANAGERS: u64 = 64;

/// 一条人类经理执教的俱乐部记录。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct HumanClub {
    uid: u32,
    /// 俱乐部对象地址；只在本次进程内有效。
    address: u64,
}

fn main() -> ExitCode {
    match run(std::env::args().skip(1)) {
        Ok(clubs) => {
            for club in clubs {
                println!("{}", club.uid);
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(mut args: impl Iterator<Item = String>) -> Result<Vec<HumanClub>, String> {
    let mut pid = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--pid" => {
                let value = args.next().ok_or("--pid needs a value")?;
                pid = Some(
                    value
                        .parse::<u32>()
                        .map_err(|_| format!("invalid pid: {value}"))?,
                );
            }
            "-h" | "--help" => {
                print_help();
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }

    let pid = match pid {
        Some(pid) => pid,
        None => find_game(None).map_err(|error| error.to_string())?,
    };
    let process = Process::open_read(pid)
        .map_err(|error| format!("could not open process {pid}: {error}"))?;
    let session = Session::connect(process, ArraySource::ProfileFirst)
        .map_err(|error| format!("could not read the game: {error}"))?;
    human_clubs(&session)
}

fn print_help() {
    println!(
        "\
Read the club a human manager runs in Football Manager 27.

Usage: fm27-human-club [--pid <pid>]

  --pid <pid>  read this process instead of looking for the game
  -h, --help   show this help

Prints the club UID, one per line. Exits with an error when no human club
can be read, for example at the main menu before a save is loaded."
    );
}

/// 从训练经理的经理列表读取人类经理执教的俱乐部，按 UID 去重。
fn human_clubs(session: &Session) -> Result<Vec<HumanClub>, String> {
    let familiarity = session
        .layout
        .familiarity
        .as_ref()
        .ok_or("this build does not place the training manager")?;
    let place = session
        .manager_place(Manager::Training)
        .ok_or("the training manager was not found")?;
    let process = &session.process;
    let read = |at: u64| {
        process
            .read_u64(at)
            .map_err(|error| format!("could not read {at:#x}: {error}"))
    };

    let manager = read(session.plugin.base + place.rva)?;
    if !is_user_pointer(manager) {
        return Err(format!(
            "the training manager at {manager:#x} is not a user pointer"
        ));
    }
    let begin = read(manager + familiarity.managers)?;
    let end = read(manager + familiarity.managers + 8)?;
    if !is_user_pointer(begin)
        || end < begin
        || !(end - begin).is_multiple_of(8)
        || end - begin > 8 * MOST_MANAGERS
    {
        return Err(format!(
            "the training manager's keeper list {begin:#x}..{end:#x} is not a list of managers"
        ));
    }

    let mut clubs: Vec<HumanClub> = Vec::new();
    for at in (begin..end).step_by(8) {
        let keeper = read(at)?;
        if !is_user_pointer(keeper) {
            continue;
        }
        let address = read(keeper + familiarity.club)?;
        if !is_user_pointer(address) {
            continue;
        }
        let uid = process
            .read_u32(address + session.layout.club.uid)
            .map_err(|error| format!("could not read the club UID at {address:#x}: {error}"))?;
        if uid != 0 && !clubs.iter().any(|club| club.uid == uid) {
            clubs.push(HumanClub { uid, address });
        }
    }

    if clubs.is_empty() {
        return Err("the training manager keeps no human club (is a save loaded?)".to_owned());
    }
    Ok(clubs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unknown_arguments() {
        assert!(run(["--nope".to_owned()].into_iter()).is_err());
    }

    #[test]
    fn rejects_a_missing_pid() {
        assert!(run(["--pid".to_owned()].into_iter()).is_err());
    }

    #[test]
    fn rejects_a_pid_that_is_not_a_number() {
        assert!(run(["--pid".to_owned(), "game".to_owned()].into_iter()).is_err());
    }
}
