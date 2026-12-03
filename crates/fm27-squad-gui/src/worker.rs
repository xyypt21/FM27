//! 持有游戏连接的线程。窗口发送 [`Command`] 并读取 [`Event`]；窗口线程不读取内存，
//! 因此即使读取很慢也不会冻结界面。

use std::collections::HashSet;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use fm27_game_read::{AgreedMove, GameRead, TeamPlayer, date_text};
use fm27_growth_model::{
    Candidate, FilledSquad, GrowthSettings, Ymd, age_tenths_on, build_squad, depth_quotas, parse_formation,
};
use fmlibre_core::{FmDate, Session};

/// 读取阵容的间隔。
pub const REFRESH: Duration = Duration::from_secs(30);

/// 找不到游戏时，等待多久再重试。
const RECONNECT: Duration = Duration::from_secs(3);

/// worker 醒来以连接、刷新或取命令的间隔。
const TICK: Duration = Duration::from_millis(500);

pub enum Command {
    Refresh,
    Settings(GrowthSettings),
}

pub enum Event {
    Status(String),
    Connected,
    Report(Box<Result<SquadView, String>>),
}

/// 一次报告，包含游戏日期和状态行显示的计数。
pub struct SquadView {
    pub squad: FilledSquad,
    pub date: Option<String>,
    /// 受控球队列出的球员数量（每人只计一次）。
    pub players: usize,
    /// 因已同意离队而被排除的球员数量，以及因已同意加盟而加入的球员数量。
    pub leaving: usize,
    pub joining: usize,
    /// 无法读取已同意转会时的原因。
    pub transfer_error: Option<String>,
    pub updated: String,
}

struct Read {
    date: Option<FmDate>,
    candidates: Vec<Candidate>,
    leaving: usize,
    joining: usize,
    transfer_error: Option<String>,
}

/// 启动 worker 线程，并把两个 channel 的两端交给窗口。
pub fn spawn(settings: GrowthSettings) -> (Sender<Command>, Receiver<Event>) {
    let (commands, inbox) = std::sync::mpsc::channel();
    let (events, outbox) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("fm27-squad".to_owned())
        .spawn(move || run(inbox, events, settings))
        .expect("the worker thread starts");
    (commands, outbox)
}

fn run(commands: Receiver<Command>, events: Sender<Event>, mut settings: GrowthSettings) {
    let mut session: Option<Session> = None;
    let mut read: Option<Read> = None;
    let mut next_connect = Instant::now();
    let mut next_refresh = Instant::now();
    let mut last_connect_error: Option<String> = None;

    loop {
        if session.is_none() && Instant::now() >= next_connect {
            connect(&mut session, &events, &mut last_connect_error);
            if session.is_some() {
                next_refresh = Instant::now();
            } else {
                next_connect = Instant::now() + RECONNECT;
            }
        }

        if session.is_some() && Instant::now() >= next_refresh {
            read_now(session.as_ref(), &settings, &events, &mut read);
            next_refresh = Instant::now() + REFRESH;
        }

        let command = match commands.recv_timeout(TICK) {
            Ok(command) => Some(command),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => break,
        };

        if let Some(command) = command {
            match command {
                Command::Refresh => {
                    if session.is_some() {
                        read_now(session.as_ref(), &settings, &events, &mut read);
                        next_refresh = Instant::now() + REFRESH;
                    }
                }
                Command::Settings(new) => {
                    settings = new;
                    // 阵型变化不需要重新读取内存：球员还是同一批。
                    if let Some(read) = read.as_ref() {
                        report(read, &settings, &events);
                    }
                }
            }
        }

        // 保持两次读取之间的等待较短，以便及时处理窗口自己的命令。
        if session.is_some() && Instant::now() >= next_refresh {
            read_now(session.as_ref(), &settings, &events, &mut read);
            next_refresh = Instant::now() + REFRESH;
        }
    }
}

fn connect(session: &mut Option<Session>, events: &Sender<Event>, last_error: &mut Option<String>) {
    match fm27_game_read::connect() {
        Ok(connected) => {
            let summary = summarize(&connected);
            *session = Some(connected);
            *last_error = None;
            let _ = events.send(Event::Connected);
            let _ = events.send(Event::Status(summary));
        }
        Err(error) => {
            *session = None;
            // 每隔几秒重试一次，不能把同一条失败消息刷屏。
            if last_error.as_deref() != Some(error.as_str()) {
                let _ = events.send(Event::Connected);
                let _ = events.send(Event::Status(error.clone()));
            }
            *last_error = Some(error);
        }
    }
}

fn summarize(session: &Session) -> String {
    let mut lines = vec![format!("Connected: {}", session.game.name())];
    lines.push(match session.game_date() {
        Some(date) => format!("In-game date: {}", date_text(date)),
        None => "In-game date: not readable (is a save loaded?)".to_owned(),
    });
    match session.human_clubs() {
        Ok(clubs) if clubs.is_empty() => lines.push("Human manager clubs: none".to_owned()),
        Ok(clubs) => {
            let names: Vec<&str> = clubs.iter().map(|club| club.name.as_str()).collect();
            lines.push(format!("Human manager clubs: {}", names.join(", ")));
        }
        Err(error) => lines.push(format!("Human manager clubs: {error}")),
    }
    lines.join(" | ")
}

fn read_now(session: Option<&Session>, settings: &GrowthSettings, events: &Sender<Event>, cache: &mut Option<Read>) {
    let Some(session) = session else {
        return;
    };
    match read_squad(session) {
        Ok(read) => {
            report(&read, settings, events);
            *cache = Some(read);
        }
        Err(error) => {
            let _ = events.send(Event::Report(Box::new(Err(error))));
        }
    }
}

/// 读取一次人类经理的俱乐部、球队和 B 队，以及它们的球员。已同意离队的球员会被排除，
/// 已同意加盟的球员会被加入，得到游戏届时将拥有的阵容。仅读取内存。
fn read_squad(session: &Session) -> Result<Read, String> {
    let date = session.game_date();
    let clubs = session.human_clubs()?;
    let mut teams: Vec<u64> = Vec::new();
    for club in &clubs {
        teams.extend(session.team_objects_at(club.address, club.uid).unwrap_or_default());
        teams.extend(session.linked_team_addresses(club.address));
    }
    teams.sort_unstable();
    teams.dedup();
    let own: HashSet<u64> = teams.iter().copied().collect();

    // 已同意的转会只读取一次；无法读取时保持原阵容不变。
    let (moves, transfer_error) = match session.agreed_moves() {
        Ok(moves) => (moves, None),
        Err(error) => (Vec::new(), Some(error.to_string())),
    };

    // 每名属于我们的球员只读取一次。当球员加入的球队不属于我们时，视为已同意离队：
    // 自由转会报价不会指定雇用他的球队，因此需要根据球员本身判断哪些转会是离队。
    let mut roster = Vec::new();
    let mut roster_uids = HashSet::new();
    for team in teams {
        for player in session.team_players(team).unwrap_or_default() {
            if roster_uids.insert(player.uid) {
                roster.push(player);
            }
        }
    }
    let (leaving, joining_uids) = classify_moves(&own, &roster_uids, &moves);

    let mut candidates = Vec::new();
    let mut left = 0;
    for player in roster {
        if leaving.contains(&player.uid) {
            left += 1;
            continue;
        }
        // 当前球队不属于我们的球员，是租借到其他俱乐部效力。
        let loaned_out = player.team.is_some_and(|team| !own.contains(&team));
        if let Some(candidate) = candidate(&player, date, loaned_out) {
            candidates.push(candidate);
        }
    }

    // 已同意加盟我方球队的球员，从游戏执行转会当天起为我方效力。
    let mut joining = 0;
    for moved in moves.iter().filter(|moved| joining_uids.contains(&moved.uid)) {
        if let Some(candidate) = candidate(&moved.player, date, false) {
            candidates.push(candidate);
            joining += 1;
        }
    }
    Ok(Read { date, candidates, leaving: left, joining, transfer_error })
}

/// 从俱乐部角度看待一次转会：涉及哪名球员，以及他加入哪支球队。
trait MoveFacts {
    fn uid(&self) -> u32;
    fn buyer(&self) -> u64;
}

impl MoveFacts for AgreedMove {
    fn uid(&self) -> u32 {
        self.uid
    }

    fn buyer(&self) -> u64 {
        self.buyer_team
    }
}

/// 把已同意的转会分成离队球员和加盟球员。名单中球员的买方不是我方球队时离队；
/// 买方是我方球队且尚未计入的球员加盟。同时有两类转会的球员按离队处理。
/// 深度表和出售列表共用这个结果。
fn classify_moves(own: &HashSet<u64>, roster: &HashSet<u32>, moves: &[impl MoveFacts]) -> (HashSet<u32>, HashSet<u32>) {
    let leaving: HashSet<u32> = moves
        .iter()
        .filter(|moved| roster.contains(&moved.uid()) && !own.contains(&moved.buyer()))
        .map(MoveFacts::uid)
        .collect();
    let mut counted = roster.clone();
    let joining = moves
        .iter()
        .filter(|moved| own.contains(&moved.buyer()) && !leaving.contains(&moved.uid()) && counted.insert(moved.uid()))
        .map(MoveFacts::uid)
        .collect();
    (leaving, joining)
}

/// 供阵容规则使用的一名球员；PA 是范围或其他数值不合理时返回 `None`。
fn candidate(player: &TeamPlayer, date: Option<FmDate>, loaned_out: bool) -> Option<Candidate> {
    // FM 会把 PA 保存为带负数的范围；Python 工具也会跳过这类记录。
    if !(1..=200).contains(&i32::from(player.current_ability))
        || !(1..=200).contains(&i32::from(player.potential_ability))
    {
        return None;
    }
    let age = match (player.date_of_birth, date) {
        (Some(birth), Some(today)) => {
            age_tenths_on(Ymd::new(birth.year, birth.month, birth.day), Ymd::new(today.year, today.month, today.day))
        }
        _ => None,
    };
    Some(Candidate {
        uid: player.uid,
        name: player.name.clone(),
        age,
        ca: player.current_ability,
        pa: player.potential_ability,
        positions: player.positions.iter().map(|position| (*position).to_owned()).collect(),
        loaned_out,
        transfer_listed: player.transfer_listed,
    })
}

fn report(read: &Read, settings: &GrowthSettings, events: &Sender<Event>) {
    // 窗口在输入时已校验阵型；这里是最后一道防线。
    let formation =
        parse_formation(&settings.formation).and_then(|formation| depth_quotas(&formation).map(|_| formation));
    if let Err(error) = formation {
        let _ = events.send(Event::Report(Box::new(Err(format!("Formation: {error}")))));
        return;
    }
    match build_squad(&read.candidates, settings) {
        Ok(squad) => {
            let _ = events.send(Event::Report(Box::new(Ok(SquadView {
                date: read.date.map(date_text),
                players: read.candidates.len(),
                leaving: read.leaving,
                joining: read.joining,
                transfer_error: read.transfer_error.clone(),
                updated: chrono::Local::now().format("%H:%M:%S").to_string(),
                squad,
            }))));
        }
        Err(error) => {
            let _ = events.send(Event::Report(Box::new(Err(error))));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct StubMove {
        uid: u32,
        buyer: u64,
    }

    impl MoveFacts for StubMove {
        fn uid(&self) -> u32 {
            self.uid
        }

        fn buyer(&self) -> u64 {
            self.buyer
        }
    }

    #[test]
    fn an_agreed_move_takes_a_player_out_and_brings_one_in() {
        let own = HashSet::from([10, 11]);
        let roster = HashSet::from([1, 2, 3]);
        let moves = [
            StubMove { uid: 1, buyer: 20 }, // 其他俱乐部：离队
            StubMove { uid: 2, buyer: 10 }, // 我方球队：留下
            StubMove { uid: 4, buyer: 11 }, // 我方球队：加盟
            StubMove { uid: 5, buyer: 20 }, // 其他俱乐部，与我方无关：忽略
        ];
        let (leaving, joining) = classify_moves(&own, &roster, &moves);
        assert_eq!(leaving, HashSet::from([1]));
        assert_eq!(joining, HashSet::from([4]));
    }

    #[test]
    fn a_player_with_moves_both_ways_is_leaving() {
        let own = HashSet::from([10]);
        let roster = HashSet::from([1]);
        let moves = [StubMove { uid: 1, buyer: 20 }, StubMove { uid: 1, buyer: 10 }];
        let (leaving, joining) = classify_moves(&own, &roster, &moves);
        assert_eq!(leaving, HashSet::from([1]));
        assert!(joining.is_empty());
    }
}
