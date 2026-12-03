//! Reads a player from one object, without the game's player array.
//!
//! A copy of the targeted read `fmlibre-core` does for its squad screen, so the growth tools can read a team list
//! without the core exposing it.

use std::collections::HashMap;

use fmlibre_core::{
    ContractLayout, FmDate, PLAYABLE_RATING, POSITIONS, PlayerLayout, is_name_like, read_fm_string, read_name_entry,
};
use fmlibre_mem::{Process, is_user_pointer};

/// A player read from one team's list, without the game's player array: the fields the growth tools need, and where
/// his object is, so a later write need not read the list again.
#[derive(Debug, Clone)]
pub struct TeamPlayer {
    pub uid: u32,
    pub name: String,
    pub date_of_birth: Option<FmDate>,
    pub current_ability: u16,
    pub potential_ability: i16,
    /// Whether his club has put him on the transfer list, and on the loan list.
    pub transfer_listed: bool,
    pub loan_listed: bool,
    /// The positions he can play (rated at least [`PLAYABLE_RATING`]), best first, as [`POSITIONS`] keys.
    pub positions: Vec<&'static str>,
    /// The team he plays for now, when its pointer is readable; used to tell a player on loan at another club.
    pub team: Option<u64>,
    /// The team his contract ties him to, when its pointer is readable; the employer of a player on loan here.
    pub employer_team: Option<u64>,
    pub address: u64,
    /// How far this object's person block is shifted (see [`PlayerLayout::person_block_shifts`]).
    pub shift: u64,
}

/// Reads `object` as a player, keeping the shift found for its class in `shifts`.
pub(crate) fn read_player(
    process: &Process,
    p: &PlayerLayout,
    c: &ContractLayout,
    object: u64,
    shifts: &mut HashMap<u64, u64>,
) -> Option<TeamPlayer> {
    if !is_user_pointer(object) {
        return None;
    }
    let class = process.read_u64(object).ok()?;
    let shift = *shifts.entry(class).or_insert_with(|| person_shift(process, p, object));
    let at = |offset: u64| object + p.at(offset, shift);
    let uid = process.read_u32(at(p.uid)).ok().filter(|&uid| uid != 0)?;
    let u16_at =
        |offset: u64| process.read_bytes(at(offset), 2).ok().map(|bytes| u16::from_le_bytes([bytes[0], bytes[1]]));
    let u64_at = |offset: u64| process.read_u64(at(offset)).unwrap_or(0);
    let positions = process
        .read_bytes(at(p.positions), POSITIONS.len())
        .ok()
        .map(|bytes| {
            let mut ratings = [0u8; POSITIONS.len()];
            ratings.copy_from_slice(&bytes);
            natural_positions(&ratings)
        })
        .unwrap_or_default();
    let team = Some(u64_at(p.team)).filter(|&team| is_user_pointer(team));
    let contract = Some(u64_at(p.contract)).filter(|&contract| is_user_pointer(contract));
    let employer_team =
        contract.and_then(|contract| process.read_u64(contract + c.team).ok()).filter(|&team| is_user_pointer(team));
    let listing = contract
        .and_then(|contract| process.read_bytes(contract + c.listing, 1).ok())
        .and_then(|bytes| bytes.first().copied())
        .unwrap_or(0);
    let full_name = read_fm_string(process, u64_at(p.full_name));
    let (common, first, last) = (
        read_name_entry(process, u64_at(p.common_name)),
        read_name_entry(process, u64_at(p.first_name)),
        read_name_entry(process, u64_at(p.last_name)),
    );
    Some(TeamPlayer {
        uid,
        name: display_name(common, first, last, full_name.as_ref(), uid),
        date_of_birth: FmDate::from_raw(u16_at(p.date_of_birth)?, u16_at(p.date_of_birth + 2)?),
        current_ability: u16_at(p.current_ability)?,
        potential_ability: u16_at(p.potential_ability)? as i16,
        transfer_listed: listing & 1 != 0,
        loan_listed: listing & 2 != 0,
        positions,
        team,
        employer_team,
        address: object,
        shift,
    })
}

/// Positions rated at least [`PLAYABLE_RATING`], best first.
fn natural_positions(ratings: &[u8; POSITIONS.len()]) -> Vec<&'static str> {
    let mut playable: Vec<(u8, usize)> =
        ratings.iter().enumerate().filter(|&(_, &r)| r >= PLAYABLE_RATING).map(|(i, &r)| (r, i)).collect();
    playable.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    playable.into_iter().map(|(_, i)| POSITIONS[i]).collect()
}

/// The name FM shows for a person: the common name if set, otherwise first and last name, otherwise the full name.
fn display_name(
    common: Option<String>,
    first: Option<String>,
    last: Option<String>,
    full: Option<&String>,
    uid: u32,
) -> String {
    common
        .or_else(|| match (first, last) {
            (Some(first), Some(last)) => Some(format!("{first} {last}")),
            (first, last) => first.or(last),
        })
        .or_else(|| full.cloned())
        .unwrap_or_else(|| format!("UID {uid}"))
}

/// How far this object's person block is shifted, from the shift under which most of his name reads.
fn person_shift(process: &Process, p: &PlayerLayout, object: u64) -> u64 {
    let mut best = (0, 0);
    for &shift in &p.person_block_shifts {
        let score = name_score(process, p, object, shift);
        if score > best.0 {
            best = (score, shift);
        }
    }
    best.1
}

/// How many of a player's name parts (full name, first, last) decode under `shift`; zero when the UID is unset.
fn name_score(process: &Process, p: &PlayerLayout, object: u64, shift: u64) -> u32 {
    if !process.read_u32(object + p.at(p.uid, shift)).is_ok_and(|uid| uid != 0) {
        return 0;
    }
    let pointer_at = |offset: u64| process.read_u64(object + p.at(offset, shift)).unwrap_or(0);
    let named = |text: Option<String>| u32::from(text.is_some_and(|t| is_name_like(&t)));
    named(read_fm_string(process, pointer_at(p.full_name)))
        + named(read_name_entry(process, pointer_at(p.first_name)))
        + named(read_name_entry(process, pointer_at(p.last_name)))
}
