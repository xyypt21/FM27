//! Targeted reads of the FM27 game for the growth tools.
//!
//! These are the same targeted reads the editor makes for its squad screen: the clubs the human managers run, the
//! teams of a club, its linked teams, a team's players and the moves the game has agreed. They live here rather than in
//! `fmlibre-core` so the editor's core stays the upstream one, and they use only the core's public API.
//!
//! A read starts from a pointer the game itself names (the training manager's list of managers, a club's team list),
//! so no full array is scanned. The one exception is the transfer manager: a build whose profile places the training
//! manager puts the transfer manager's static pointer a fixed distance before it; where that check fails, the manager
//! is looked for by its class, once.

#![cfg(any(windows, target_os = "macos"))]

mod player;
mod pointer;

use std::collections::HashMap;
use std::sync::Mutex;

use fmlibre_core::{FmDate, Manager, Session, is_name_like, read_fm_string, rtti};
use fmlibre_mem::is_user_pointer;
use pointer::PointerList;

pub use player::TeamPlayer;

/// The most human managers a save may list; beyond this the training manager is not one the editor understands.
const MOST_MANAGERS: u64 = 64;
/// The most teams of one club the growth tools read; clubs have a handful.
const MOST_TEAMS: u64 = 16;
/// The most offers the transfer manager's list may hold.
const MOST_OFFERS: u64 = 200_000;
/// The transfer manager's static pointer sits this far before the training manager's on the builds read so far.
const TRAINING_TO_TRANSFER: u64 = 0x9C8;
/// An offer's state once it is agreed and waiting for the day of the move.
const AGREED: u8 = 19;
/// An offer's kind for a loan.
const LOAN: u8 = 1;

/// A club as one object names it, read at an address without the club array: its UID, name and where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClubIdentity {
    pub uid: u32,
    pub name: String,
    pub address: u64,
}

/// A transfer or loan the game has agreed for a later day.
#[derive(Debug, Clone)]
pub struct AgreedMove {
    /// The player, read from the object the offer names.
    pub player: TeamPlayer,
    pub uid: u32,
    pub name: String,
    /// The team he joins, and the team that employs him now (0 when he has none).
    pub buyer_team: u64,
    pub seller_team: u64,
    /// The day the game makes the move.
    pub move_day: Option<FmDate>,
    /// Whether the move is a loan.
    pub loan: bool,
}

/// The targeted reads the growth tools make of a connected game.
pub trait GameRead {
    /// The club at `address`, read without the club array. `None` where the object is not a club.
    fn club_at(&self, address: u64) -> Option<ClubIdentity>;

    /// The clubs the human managers run, from the training manager's list. Only clubs that list teams of their own
    /// are kept. Only reads memory.
    fn human_clubs(&self) -> Result<Vec<ClubIdentity>, String>;

    /// The teams of the club at `club` whose UID is `uid`, each pointing back at it.
    fn team_objects_at(&self, club: u64, uid: u32) -> Result<Vec<u64>, String>;

    /// The senior teams of other clubs that the club at `club` runs (its B team), as team addresses.
    fn linked_team_addresses(&self, club: u64) -> Vec<u64>;

    /// The players a team lists, read from their objects without the game's player array.
    fn team_players(&self, team: u64) -> Result<Vec<TeamPlayer>, String>;

    /// The transfers and loans the game has agreed and will make on their day (offers in state 19).
    fn agreed_moves(&self) -> Result<Vec<AgreedMove>, String>;
}

impl GameRead for Session {
    fn club_at(&self, address: u64) -> Option<ClubIdentity> {
        let c = &self.layout.club;
        if !is_user_pointer(address) {
            return None;
        }
        let uid = self.process.read_u32(address + c.uid).ok().filter(|&uid| uid != 0)?;
        let name = read_fm_string(&self.process, self.process.read_u64(address + c.name).ok()?)?;
        is_name_like(&name).then_some(ClubIdentity { uid, name, address })
    }

    fn human_clubs(&self) -> Result<Vec<ClubIdentity>, String> {
        let familiarity = self.layout.familiarity.as_ref().ok_or("this build does not place the training manager")?;
        let place = self.manager_place(Manager::Training).ok_or("the training manager was not found")?;
        let process = &self.process;
        let root = process.read_u64(self.plugin.base + place.rva).map_err(|error| error.to_string())?;
        if !is_user_pointer(root) {
            return Err("the training manager's pointer is not one the editor understands".to_owned());
        }
        let first = process.read_u64(root + familiarity.managers).map_err(|error| error.to_string())?;
        let last = process.read_u64(root + familiarity.managers + 8).map_err(|error| error.to_string())?;
        if !is_user_pointer(first) || last < first || last - first > 8 * MOST_MANAGERS {
            return Err("the training manager's list of managers is not one the editor understands".to_owned());
        }
        let mut clubs: Vec<ClubIdentity> = Vec::new();
        for at in (first..last).step_by(8) {
            let Ok(keeper) = process.read_u64(at) else {
                continue;
            };
            if !is_user_pointer(keeper) {
                continue;
            }
            let Ok(address) = process.read_u64(keeper + familiarity.club) else {
                continue;
            };
            let Some(club) = self.club_at(address) else {
                continue;
            };
            if clubs.iter().any(|seen| seen.address == club.address) {
                continue;
            }
            // A club lists teams of its own: the ones the callers will walk.
            if self.team_objects_at(club.address, club.uid).is_ok_and(|teams| !teams.is_empty()) {
                clubs.push(club);
            }
        }
        if clubs.is_empty() && first != last {
            return Err("the training manager's clubs are not ones the editor understands".to_owned());
        }
        Ok(clubs)
    }

    fn team_objects_at(&self, club: u64, uid: u32) -> Result<Vec<u64>, String> {
        let (c, t) = (&self.layout.club, &self.layout.team);
        let not_a_club = || format!("the object is not the club with UID {uid}");
        if !is_user_pointer(club) || self.process.read_u32(club + c.uid).map_err(|error| error.to_string())? != uid {
            return Err(not_a_club());
        }
        let Some(list) = PointerList::read(&self.process, club + c.teams)? else {
            return Ok(Vec::new());
        };
        if list.len() > MOST_TEAMS {
            return Err(not_a_club());
        }
        let teams = list.elements(&self.process)?;
        for &team in &teams {
            if !is_user_pointer(team)
                || self.process.read_u64(team + t.club).map_err(|error| error.to_string())? != club
            {
                return Err(not_a_club());
            }
        }
        Ok(teams)
    }

    fn linked_team_addresses(&self, club: u64) -> Vec<u64> {
        let (c, t) = (&self.layout.club, &self.layout.team);
        let Some(offset) = c.linked_teams else {
            return Vec::new();
        };
        let Ok(Some(list)) = PointerList::read(&self.process, club + offset) else {
            return Vec::new();
        };
        if list.len() > MOST_TEAMS {
            return Vec::new();
        }
        let Ok(entries) = list.elements(&self.process) else {
            return Vec::new();
        };
        entries
            .into_iter()
            .filter(|&team| {
                if !is_user_pointer(team) {
                    return false;
                }
                let Ok(owner) = self.process.read_u64(team + t.club) else {
                    return false;
                };
                is_user_pointer(owner)
                    && owner != club
                    && self.process.read_u32(owner + c.uid).is_ok_and(|uid| uid != 0)
                    && PointerList::read(&self.process, owner + c.teams).ok().flatten().is_some_and(|own| {
                        own.len() <= MOST_TEAMS && own.elements(&self.process).is_ok_and(|teams| teams.contains(&team))
                    })
            })
            .collect()
    }

    fn team_players(&self, team: u64) -> Result<Vec<TeamPlayer>, String> {
        let Some(list) = PointerList::read(&self.process, team + self.layout.team.players)? else {
            return Ok(Vec::new());
        };
        let objects = list.elements(&self.process)?;
        let mut shifts: HashMap<u64, u64> = HashMap::new();
        Ok(objects
            .into_iter()
            .filter_map(|object| {
                player::read_player(&self.process, &self.layout.player, &self.layout.contract, object, &mut shifts)
            })
            .collect())
    }

    fn agreed_moves(&self) -> Result<Vec<AgreedMove>, String> {
        let Some(t) = self.layout.transfers.as_ref() else {
            return Ok(Vec::new());
        };
        let Some(manager) = transfer_manager(self, &t.manager_class) else {
            return Ok(Vec::new());
        };
        let offers = PointerList::read_up_to(&self.process, manager + t.offers, MOST_OFFERS)?
            .ok_or("the transfer manager's offers are not a list the editor understands")?;
        // The offers are the manager's own list, nearly all of them not agreed yet: check an offer's class only for the
        // few that are, as finding the classes by name over the whole plugin takes many seconds.
        let transfer_class = rtti::mangled(&t.offer_class);
        let loan_class = t.loan.as_ref().map(|loan| rtti::mangled(&loan.offer_class));
        let identity = self.layout.player.identity();
        let today = self.game_date();
        let mut shifts: HashMap<u64, u64> = HashMap::new();
        let mut moves: Vec<AgreedMove> = Vec::new();
        for offer in offers.elements(&self.process)? {
            if !is_user_pointer(offer) {
                continue;
            }
            let Ok(state) = self.process.read_bytes(offer + t.offer_state, 1) else {
                continue;
            };
            if state[0] != AGREED {
                continue;
            }
            // Where the platform's class names can be read, the offer must be one of a transfer or a loan; where they
            // cannot, the state and the fields tell.
            if let Some(name) = rtti::class_of(&self.process, &self.plugin, offer)
                && name != transfer_class
                && loan_class.as_ref() != Some(&name)
            {
                continue;
            }
            let Ok(person) = self.process.read_u64(offer + t.offer_person) else {
                continue;
            };
            let Ok(buyer) = self.process.read_u64(offer + t.offer_buyer) else {
                continue;
            };
            // The offer names the player's identity block, which sits `identity` bytes into his object.
            let Some(object) = person.checked_sub(identity).filter(|_| is_user_pointer(person)) else {
                continue;
            };
            if !is_user_pointer(buyer) {
                continue;
            }
            let seller = self.process.read_u64(offer + t.offer_seller).unwrap_or(0);
            let word = self.process.read_u32(offer + t.offer_move_day).unwrap_or(0);
            let move_day = FmDate::from_raw((word & 0xFFFF) as u16, (word >> 16) as u16);
            // An offer is waiting only while its day is still ahead: the game makes it on the day (state 20), and an
            // old entry left agreed is not a move to come.
            if let Some(today) = today
                && move_day.is_none_or(|day| day <= today)
            {
                continue;
            }
            let Some(player) =
                player::read_player(&self.process, &self.layout.player, &self.layout.contract, object, &mut shifts)
                    .filter(|player| player.uid != 0)
            else {
                continue;
            };
            let kind = self.process.read_bytes(offer + t.offer_kind, 1).map(|byte| byte[0]).unwrap_or(0);
            let (uid, name) = (player.uid, player.name.clone());
            moves.push(AgreedMove {
                player,
                uid,
                name,
                buyer_team: buyer,
                seller_team: seller,
                move_day,
                loan: kind == LOAN,
            });
        }
        // A player can have more than one agreed offer listed; keep the move on the latest day.
        moves.sort_by_key(|moved| (moved.uid, std::cmp::Reverse(moved.move_day)));
        moves.dedup_by_key(|moved| moved.uid);
        Ok(moves)
    }
}

/// The transfer manager cache: the plugin base it was found under, and the manager with its vtable, or `None` when
/// the search under that base found none.
type KeptManager = Option<(u64, Option<(u64, u64)>)>;

/// The game's one transfer manager, kept while its vtable is still there (the game makes another when it loads a save).
/// A base whose class cannot be found is remembered too, so the search is not repeated on every refresh.
fn transfer_manager(session: &Session, class: &str) -> Option<u64> {
    static KEPT: Mutex<KeptManager> = Mutex::new(None);
    let base = session.plugin.base;
    let mut kept = KEPT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((kept_base, found)) = *kept
        && kept_base == base
    {
        match found {
            Some((manager, vtable)) if session.process.read_u64(manager).ok() == Some(vtable) => {
                return Some(manager);
            }
            None => return None,
            // The vtable changed: the game made another manager, so look again.
            Some(_) => {}
        }
    }
    let found = find_transfer_manager(session, class)
        .and_then(|manager| session.process.read_u64(manager).ok().map(|vtable| (manager, vtable)));
    *kept = Some((base, found));
    found.map(|(manager, _)| manager)
}

/// Looks for the transfer manager: the static pointer the builds read so far keep before the training manager's, and
/// where that check fails, the one object of the manager's class.
fn find_transfer_manager(session: &Session, class: &str) -> Option<u64> {
    let (process, plugin) = (&session.process, &session.plugin);
    let expected = rtti::mangled(class);
    let before_training = session
        .profile
        .as_ref()
        .and_then(|profile| profile.training_manager)
        .and_then(|rva| rva.checked_sub(TRAINING_TO_TRANSFER));
    if let Some(rva) = before_training
        && let Ok(manager) = process.read_u64(plugin.base + rva)
        && is_user_pointer(manager)
        && rtti::class_of(process, plugin, manager).is_some_and(|name| name == expected)
    {
        return Some(manager);
    }
    let vtables = rtti::vtables(process, plugin, class);
    if vtables.is_empty() {
        return None;
    }
    let objects = rtti::objects(process, plugin, &vtables).ok()?;
    let managers: Vec<u64> = objects.into_values().flatten().collect();
    match managers[..] {
        [one] => Some(one),
        _ => None,
    }
}
