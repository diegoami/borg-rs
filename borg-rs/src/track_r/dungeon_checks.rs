//! Dungeon interruption and departure eligibility checks.

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BounceResponse {
    Continue,
    ClearGoal,
    ForgetTargets,
    Leave,
}

impl fmt::Display for BounceResponse {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Bounce {
    pub depth: i32,
    pub count: i16,
}

impl Bounce {
    pub(crate) fn response(self) -> BounceResponse {
        use BounceResponse::*;
        match (self.depth, self.count) {
            (0, _) => Continue,
            (_, 300..=303) => ClearGoal,
            (_, 500..=503) => ForgetTargets,
            (_, 700..) => Leave,
            _ => Continue,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Breeders {
    pub count: i32,
    pub level: i32,
    pub recall: i32,
    pub ignoring: bool,
    pub elapsed: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BreederResponse {
    pub close_doors: bool,
    pub ignore: bool,
    pub leave: bool,
}

impl fmt::Display for BreederResponse {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            out, "{{\"close_doors\":{},\"ignore\":{},\"leave\":{}}}",
            self.close_doors, self.ignore, self.leave
        )
    }
}

impl Breeders {
    pub(crate) fn response(self) -> BreederResponse {
        let leave = self.count >= (self.level + 2).min(5) && (self.recall <= 0 || self.level < 35);
        BreederResponse {
            close_doors: self.count >= 3,
            ignore: leave && !self.ignoring && self.elapsed >= 2_500,
            leave,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum DungeonGuard {
    Recovery { light: i32, cut: bool, poisoned: bool, food: i32 },
    PreventRetreat { remaining: i16 },
    TwitchFlight { twitches: i16 },
    ManaStair { level: i32, max_mana: i32, mana: i32, rest_prep: i32, boosted: bool },
    SafeStair { danger: i32 },
    TownCannotAffordSupplies { depth: i32, level: i32, gold: i32 },
    TooLittleToSell { quantity: i32 },
    Flee { fleeing: bool, recall_pending: bool },
    Leave { leaving: bool, recall_pending: bool, unique: bool },
    SeekMorgothPosition {
        winner: bool, near: bool, at_position: bool, glyphs: i32, blind: bool, confused: bool,
    },
    DoorDetection { recorded: bool, elapsed: i32 },
    BraveDefense { depth: i32 },
    BraveFlight { fleeing: bool, leaving: bool, scary: bool },
    InDungeon { depth: i32 },
    PowerDive { ascend: bool },
    MoneyScum { gold: i32, target: i32, depth: i32, light: i32, risky: bool },
}

impl DungeonGuard {
    pub(crate) fn applies(self) -> bool {
        use DungeonGuard::*;
        match self {
            Recovery { light, cut, poisoned, food } => light == 0 || cut || poisoned || food == 0,
            PreventRetreat { remaining } => remaining > 0,
            TwitchFlight { twitches } => twitches > 20,
            ManaStair { level, max_mana, mana, rest_prep, boosted } => {
                level < 10 && max_mana != 0 && mana == 0 && rest_prep <= 1 && !boosted
            }
            SafeStair { danger } => danger == 0,
            TownCannotAffordSupplies { depth, level, gold } => depth == 0 && level < 6 && gold < 10,
            TooLittleToSell { quantity } => quantity < 5,
            Flee { fleeing, recall_pending } => fleeing && !recall_pending,
            Leave { leaving, recall_pending, unique } => leaving && !recall_pending && !unique,
            SeekMorgothPosition { winner, near, at_position, glyphs, blind, confused } => {
                near && !winner && !at_position && glyphs >= 10 && !blind && !confused
            }
            DoorDetection { recorded, elapsed } => !recorded || elapsed >= 500,
            BraveDefense { depth } => depth == 100,
            BraveFlight { fleeing, leaving, scary } => fleeing || leaving || scary,
            InDungeon { depth } => depth != 0,
            PowerDive { ascend } => !ascend,
            MoneyScum { gold, target, depth, light, risky } => {
                target != 0 && gold < target && depth == 0 && light != 0 && !risky
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MoneyMovement {
    pub day_length: u16,
    pub game_turn: i64,
    pub borg_turn: i32,
}

impl MoneyMovement {
    pub(crate) fn applies(self) -> bool {
        let day = i64::from(self.day_length) * 10;
        let cadence = if self.game_turn % day < day / 2 { 5 } else { 2 };
        self.borg_turn % cadence != 0
    }
}

pub(crate) fn money_rest_turns(level: i32) -> i32 {
    match level {
        35.. => 500,
        15..=34 => 75,
        _ => 25,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExcavationAction {
    StoneToMud,
    DiggingRing,
    DiggingActivation,
    AdjacentShatter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ExcavationPlan(pub [ExcavationAction; 4]);

impl fmt::Display for ExcavationPlan {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{:?}\"", self.0)
    }
}

impl ExcavationPlan {
    pub(crate) fn choose() -> Self {
        use ExcavationAction::*;
        Self([StoneToMud, DiggingRing, DiggingActivation, AdjacentShatter])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_scumming_keeps_level_bands_and_the_day_night_boundary() {
        assert_eq!((money_rest_turns(14), money_rest_turns(15)), (25, 75));
        assert_eq!((money_rest_turns(34), money_rest_turns(35)), (75, 500));
        let daylight = MoneyMovement { day_length: 100, game_turn: 499, borg_turn: 5 };
        assert!(!daylight.applies());
        assert!(MoneyMovement { game_turn: 500, ..daylight }.applies());
        assert!(!MoneyMovement { game_turn: 1_000, ..daylight }.applies());
    }

    #[test]
    fn excavation_tries_the_two_item_actions_before_adjacent_shatter() {
        use ExcavationAction::*;
        assert_eq!(
            ExcavationPlan::choose().0, [StoneToMud, DiggingRing, DiggingActivation, AdjacentShatter]
        );
    }

    #[test]
    fn bounce_windows_apply_in_the_dungeon_and_preserve_the_gaps() {
        let response = |count| Bounce { depth: 1, count }.response();
        assert_eq!(response(299), BounceResponse::Continue);
        assert_eq!(response(300), BounceResponse::ClearGoal);
        assert_eq!(response(303), BounceResponse::ClearGoal);
        assert_eq!(response(304), BounceResponse::Continue);
        assert_eq!(response(500), BounceResponse::ForgetTargets);
        assert_eq!(response(503), BounceResponse::ForgetTargets);
        assert_eq!(response(504), BounceResponse::Continue);
        assert_eq!(response(699), BounceResponse::Continue);
        assert_eq!(response(700), BounceResponse::Leave);
        assert_eq!(Bounce { depth: 0, count: 700 }.response(), BounceResponse::Continue);
    }

    #[test]
    fn recalling_high_level_players_close_doors_without_leaving() {
        let input = Breeders { count: 5, level: 35, recall: 1, ignoring: false, elapsed: 2_500 };
        assert_eq!(input.response(), BreederResponse { close_doors: true, ignore: false, leave: false });
        assert_eq!(Breeders { recall: 0, ..input }.response(),
            BreederResponse { close_doors: true, ignore: true, leave: true });
        assert_eq!(Breeders { recall: 0, elapsed: 2_499, ..input }.response(),
            BreederResponse { close_doors: true, ignore: false, leave: true });
    }
}
