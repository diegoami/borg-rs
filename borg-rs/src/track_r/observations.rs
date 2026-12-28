//! Engine observations consumed by a Borg world update.

use super::{decide, Entry};
use crate::headers::__stddef_wchar_t_h::wchar_t;
use crate::headers::list_tvals_h::TV_GOLD;

use crate::borg_magic::{
    BORG_MAGIC_HIGH, BORG_MAGIC_KNOW, BORG_MAGIC_LOST, BORG_MAGIC_OKAY, BORG_MAGIC_TEST,
};

const PY_SPELL_LEARNED: i32 = 0x01;
const PY_SPELL_WORKED: i32 = 0x02;
const PY_SPELL_FORGOTTEN: i32 = 0x04;

pub(crate) fn spell_book_status(flags: i32, player_level: i32, spell_level: u8) -> u8 {
    decide(Entry::SpellBookStatus, || {
        if flags & PY_SPELL_FORGOTTEN != 0 {
            BORG_MAGIC_LOST
        } else if player_level < i32::from(spell_level) {
            BORG_MAGIC_HIGH
        } else if flags & PY_SPELL_LEARNED == 0 {
            BORG_MAGIC_OKAY
        } else if flags & PY_SPELL_WORKED == 0 {
            BORG_MAGIC_TEST
        } else {
            BORG_MAGIC_KNOW
        }
    })
}

#[cfg(test)]
#[test]
fn book_spell_status_keeps_forgotten_and_level_precedence() {
    let known = PY_SPELL_LEARNED | PY_SPELL_WORKED;
    assert_eq!(spell_book_status(PY_SPELL_FORGOTTEN | known, 9, 10), BORG_MAGIC_LOST);
    assert_eq!(spell_book_status(known, 9, 10), BORG_MAGIC_HIGH);
    assert_eq!(spell_book_status(PY_SPELL_WORKED, 10, 10), BORG_MAGIC_OKAY);
    assert_eq!(spell_book_status(PY_SPELL_LEARNED, 10, 10), BORG_MAGIC_TEST);
    assert_eq!(spell_book_status(known, 10, 10), BORG_MAGIC_KNOW);
}

#[derive(Clone, Copy)]
pub(crate) struct PanelOffsets {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy)]
pub(crate) struct CaveExtent {
    pub width: i32,
    pub height: i32,
}

impl CaveExtent {
    pub(crate) fn read() -> Self {
        let (width, height) = crate::engine::cave_size();
        Self { width, height }
    }

    pub(crate) fn old_panel_exceeds_cave(self, old: PanelOffsets) -> bool {
        old.x > self.width || old.y > self.height
    }
}

impl PanelOffsets {
    pub(crate) fn current() -> Self {
        let panel = crate::engine::term_geometry();
        Self {
            x: panel.offset_x,
            y: panel.offset_y,
        }
    }
}

pub(crate) fn panels_along(extent: i32, mut panel_size: impl FnMut() -> i32) -> i32 {
    // Notice traditionally reads these values in order. A small cave only
    // takes the first observation; a wide cave also reads both term sizes.
    if extent > panel_size() {
        ((extent - panel_size()) * 2) / panel_size() + 1
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::{panels_along, CaveExtent, PanelOffsets};

    #[test]
    fn compact_caves_take_one_panel_size_observation() {
        let mut widths = [20].into_iter();
        assert_eq!(panels_along(20, || widths.next().unwrap()), 1);
        assert_eq!(widths.next(), None);
    }

    #[test]
    fn larger_caves_read_the_subtraction_and_divisor_in_order() {
        let mut widths = [20, 18, 12].into_iter();
        assert_eq!(panels_along(30, || widths.next().unwrap()), 3);
        assert_eq!(widths.next(), None);
    }

    #[test]
    fn stale_offsets_reset_only_after_exceeding_an_extent() {
        let cave = CaveExtent {
            width: 60,
            height: 30,
        };
        assert!(!cave.old_panel_exceeds_cave(PanelOffsets { x: 60, y: 30 }));
        assert!(cave.old_panel_exceeds_cave(PanelOffsets { x: 61, y: 30 }));
        assert!(cave.old_panel_exceeds_cave(PanelOffsets { x: 60, y: 31 }));
    }
}

#[derive(Clone, Copy)]
pub(crate) enum ScreenMatch {
    KnownMonster(MonsterMatchPass),
    KnownObject,
    NewObject,
    NewMonster,
}

impl ScreenMatch {
    pub(crate) fn is_monster(self) -> bool {
        matches!(self, Self::KnownMonster(_) | Self::NewMonster)
    }
}

pub(crate) const SCREEN_MATCH_ORDER: [ScreenMatch; 8] = [
    ScreenMatch::KnownMonster(MonsterMatchPass::new(0, false)),
    ScreenMatch::KnownObject,
    ScreenMatch::KnownMonster(MonsterMatchPass::new(1, false)),
    ScreenMatch::KnownMonster(MonsterMatchPass::new(2, false)),
    ScreenMatch::KnownMonster(MonsterMatchPass::new(3, false)),
    ScreenMatch::KnownMonster(MonsterMatchPass::new(7, true)),
    ScreenMatch::NewObject,
    ScreenMatch::NewMonster,
];

#[derive(Clone, Copy)]
pub(crate) struct MonsterMatchPass {
    radius: i32,
    allow_form_change: bool,
}

impl MonsterMatchPass {
    pub(crate) const fn new(radius: i32, allow_form_change: bool) -> Self {
        Self {
            radius,
            allow_form_change,
        }
    }

    pub(crate) fn within_radius(&mut self, distance: i32, unique: bool) -> bool {
        // A unique expands the radius for this candidate and subsequent slots.
        if unique {
            self.radius *= 2;
        }
        distance <= self.radius
    }

    pub(crate) fn motion_matches(self, distance: i32, moves: u8) -> bool {
        self.allow_form_change || distance <= i32::from(moves) / 10 + 1
    }

    pub(crate) fn appearance(
        self,
        observed: ScreenGlyph,
        race: ScreenGlyph,
        known: bool,
        mut hallucinating: impl FnMut() -> bool,
        multicolor: impl FnOnce() -> bool,
        clear: impl FnOnce() -> bool,
    ) -> MonsterAppearance {
        decide(Entry::TrackedMonsterAppearance, || {
            if !hallucinating() && observed.ch != race.ch {
                return MonsterAppearance::Reject;
            }
            if (observed.attr != race.attr || hallucinating()) && !multicolor() && !clear() {
                if self.allow_form_change && !known {
                    MonsterAppearance::Reidentify
                } else {
                    MonsterAppearance::Reject
                }
            } else {
                MonsterAppearance::Match
            }
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MonsterAppearance {
    Reject,
    Match,
    Reidentify,
}

pub(crate) fn can_observe_new_monster(race: u32, hallucinating: impl FnOnce() -> bool) -> bool {
    race != 0 && !hallucinating()
}

pub(crate) fn clear_regional_fear_after_new_monster(turns_since_need_see_invis: i32) -> bool {
    decide(Entry::NewMonsterFear, || turns_since_need_see_invis > 45)
}

#[cfg(test)]
#[test]
fn monster_match_pass_keeps_the_expanded_radius_and_motion_boundary() {
    let mut pass = MonsterMatchPass::new(2, false);
    assert!(!pass.within_radius(5, true));
    assert!(pass.within_radius(4, false));
    assert!(!pass.within_radius(5, false));
    assert!(pass.within_radius(8, true));
    assert!(pass.motion_matches(3, 29));
    assert!(!pass.motion_matches(4, 29));
    assert!(MonsterMatchPass::new(7, true).motion_matches(7, 0));
}

#[cfg(test)]
#[test]
fn monster_appearance_keeps_the_donor_query_order() {
    use std::cell::RefCell;

    let race = ScreenGlyph {
        attr: 3,
        ch: b'o'.into(),
    };
    let other_color = ScreenGlyph { attr: 4, ..race };
    let other_char = ScreenGlyph {
        ch: b'D'.into(),
        ..race
    };
    let strict = MonsterMatchPass::new(3, false);
    let relaxed = MonsterMatchPass::new(7, true);
    let reads = RefCell::new(Vec::new());
    let observe = |pass: MonsterMatchPass, glyph, known, image, multi, clear| {
        reads.borrow_mut().clear();
        let result = pass.appearance(
            glyph,
            race,
            known,
            || {
                reads.borrow_mut().push("image");
                image
            },
            || {
                reads.borrow_mut().push("multi");
                multi
            },
            || {
                reads.borrow_mut().push("clear");
                clear
            },
        );
        (result, reads.borrow().clone())
    };
    use MonsterAppearance::*;
    assert_eq!(
        observe(strict, other_char, false, false, false, false),
        (Reject, vec!["image"])
    );
    assert_eq!(
        observe(strict, race, false, false, false, false),
        (Match, vec!["image", "image"])
    );
    assert_eq!(
        observe(strict, other_color, false, false, true, false),
        (Match, vec!["image", "multi"])
    );
    assert_eq!(
        observe(strict, other_color, false, false, false, true),
        (Match, vec!["image", "multi", "clear"])
    );
    assert_eq!(
        observe(strict, other_color, false, false, false, false),
        (Reject, vec!["image", "multi", "clear"])
    );
    assert_eq!(
        observe(relaxed, other_color, true, false, false, false),
        (Reject, vec!["image", "multi", "clear"])
    );
    assert_eq!(
        observe(relaxed, other_color, false, false, false, false),
        (Reidentify, vec!["image", "multi", "clear"])
    );
    assert_eq!(
        observe(relaxed, other_char, false, true, false, false),
        (Reidentify, vec!["image", "image", "multi", "clear"])
    );
}

#[cfg(test)]
#[test]
fn new_monster_observations_keep_the_hallucination_and_fear_boundaries() {
    assert!(!can_observe_new_monster(0, || panic!("hallucination read")));
    assert!(!can_observe_new_monster(1, || true));
    assert!(can_observe_new_monster(1, || false));
    assert!(!clear_regional_fear_after_new_monster(45));
    assert!(clear_regional_fear_after_new_monster(46));
}

#[derive(Clone, Copy)]
pub(crate) struct ScreenGlyph {
    pub attr: u8,
    pub ch: wchar_t,
}

impl ScreenGlyph {
    pub(crate) fn matches_kind(self, kind: Self, flavored: bool, hallucinating: bool) -> bool {
        decide(Entry::TrackedFloorItemGlyph, || {
            // Only an unflavored potion with a non-default color needs an attribute match.
            hallucinating
                || (self.ch == kind.ch
                    && (self.attr == kind.attr
                        || kind.attr == 11
                        || kind.ch != b'!' as wchar_t
                        || flavored))
        })
    }
}

pub(crate) struct FloorObjectValue(i32);

impl FloorObjectValue {
    pub(crate) fn estimate(aware: bool, tval: i32, cost: i32) -> Self {
        Self(if !aware {
            1
        } else if tval == TV_GOLD as i32 {
            30
        } else {
            cost
        })
    }

    pub(crate) fn observed(
        self,
        fully_known: bool,
        (to_a, to_h, to_d): (i16, i16, i16),
        inscription: Option<&[u8]>,
    ) -> i32 {
        decide(Entry::NewFloorItemValue, || {
            let ignored = inscription.is_some_and(|note| note.starts_with(b"borg ignore"));
            if (fully_known && (to_a < 0 || to_d < 0 || to_h < 0)) || ignored {
                -10
            } else {
                self.0
            }
        })
    }
}

#[cfg(test)]
#[test]
fn floor_item_value_estimates_distinguish_awareness_and_gold() {
    let gold = TV_GOLD as i32;
    let potion = crate::headers::list_tvals_h::TV_POTION as i32;
    let unchanged = |value: FloorObjectValue| value.observed(true, (0, 0, 0), None);
    assert_eq!(unchanged(FloorObjectValue::estimate(false, gold, 47)), 1);
    assert_eq!(unchanged(FloorObjectValue::estimate(false, potion, 47)), 1);
    assert_eq!(unchanged(FloorObjectValue::estimate(true, gold, 47)), 30);
    assert_eq!(unchanged(FloorObjectValue::estimate(true, potion, 47)), 47);
}

#[cfg(test)]
#[test]
fn floor_item_value_uses_each_known_penalty_and_the_ignore_inscription() {
    let value = || FloorObjectValue::estimate(true, TV_GOLD as i32, 47);
    for bonuses in [(-1, 0, 0), (0, -1, 0), (0, 0, -1)] {
        assert_eq!(value().observed(true, bonuses, None), -10);
        assert_eq!(value().observed(false, bonuses, None), 30);
    }
    assert_eq!(value().observed(false, (0, 1, 2), Some(b"borg ignore")), -10);
    assert_eq!(value().observed(false, (0, 1, 2), Some(b"borg ignore this")), -10);
    assert_eq!(value().observed(true, (0, 1, 2), Some(b"keep borg ignore")), 30);
}

#[cfg(test)]
#[test]
fn floor_item_glyph_checks_preserve_the_potion_exceptions() {
    let kind = ScreenGlyph { ch: b'!' as wchar_t, attr: 3 };
    let potion = ScreenGlyph { attr: 7, ..kind };
    let other = ScreenGlyph { ch: b'?' as wchar_t, attr: 7 };
    assert!(!potion.matches_kind(kind, false, false));
    assert!(other.matches_kind(kind, false, true));

    let default_potion = ScreenGlyph { attr: 11, ..kind };
    assert!(potion.matches_kind(default_potion, false, false));
    assert!(!other.matches_kind(default_potion, false, false));
    assert!(potion.matches_kind(kind, true, false));
    assert!(other.matches_kind(ScreenGlyph { attr: 3, ..other }, false, false));
}

const MEMORY_AGE_LIMIT: i32 = 2000;

pub(crate) fn retain_monster(
    age: i32,
    hallucinating: impl FnOnce() -> bool,
    afraid: impl FnOnce() -> bool,
) -> bool {
    age < MEMORY_AGE_LIMIT && !(hallucinating() && afraid())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ObjectMemory {
    Retain,
    Forget,
    Expire,
}

impl ObjectMemory {
    pub(crate) fn observe(
        occupied: bool,
        hallucinating: impl FnOnce() -> bool,
        age: impl FnOnce() -> i32,
    ) -> Self {
        if occupied || hallucinating() {
            Self::Forget
        } else if age() >= MEMORY_AGE_LIMIT {
            Self::Expire
        } else {
            Self::Retain
        }
    }
}

#[cfg(test)]
#[test]
fn monster_memory_preserves_short_circuit_and_age_boundary() {
    assert!(!retain_monster(2000, || panic!("status read"), || panic!("fear read")));
    assert!(retain_monster(1999, || false, || panic!("fear read")));
    assert!(!retain_monster(1999, || true, || true));
}

#[cfg(test)]
#[test]
fn object_memory_forgets_occupied_or_hallucinated_objects_before_reading_age() {
    assert_eq!(
        ObjectMemory::observe(true, || panic!("status read"), || panic!("age read")),
        ObjectMemory::Forget,
    );
    assert_eq!(
        ObjectMemory::observe(false, || true, || panic!("age read")),
        ObjectMemory::Forget,
    );
    assert_eq!(ObjectMemory::observe(false, || false, || 1999), ObjectMemory::Retain);
    assert_eq!(ObjectMemory::observe(false, || false, || 2000), ObjectMemory::Expire);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RuneKnowledge {
    Known,
    Unknown,
}

impl RuneKnowledge {
    pub(crate) fn observe(
        identified: bool,
        needs_identification: bool,
        inscription: impl FnOnce() -> Vec<u8>,
    ) -> Self {
        if identified {
            Self::Known
        } else if needs_identification || inscription().windows(4).any(|part| part == b"{??}") {
            Self::Unknown
        } else {
            Self::Known
        }
    }
}

#[cfg(test)]
#[test]
fn rune_knowledge_reads_inscription_only_without_an_explicit_fact() {
    assert_eq!(RuneKnowledge::observe(true, true, || panic!("inscription read")), RuneKnowledge::Known);
    assert_eq!(RuneKnowledge::observe(false, true, || panic!("inscription read")), RuneKnowledge::Unknown);
    assert_eq!(
        RuneKnowledge::observe(false, false, || b"magic {??} x".to_vec()),
        RuneKnowledge::Unknown,
    );
    assert_eq!(RuneKnowledge::observe(false, false, || b"{?}".to_vec()), RuneKnowledge::Known);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DetectionMessage {
    Failed,
    Lit,
    Panels {
        note: &'static str,
        marks: &'static [crate::borg_update::Detect],
    },
    Unhandled,
}

impl DetectionMessage {
    pub(crate) fn observe(message: &[u8], failed: bool, current_panel: bool) -> Self {
        use crate::borg_update::Detect::{Door, Evil, Obj, Trap, Wall};

        if failed {
            return Self::Failed;
        }
        if message.starts_with(b"lite") {
            return Self::Lit;
        }
        if !current_panel {
            return Self::Unhandled;
        }
        let (note, marks): (&'static str, &'static [crate::borg_update::Detect]) =
            if message.starts_with(b"wall") {
                ("walls", &[Wall])
            } else if message.starts_with(b"trap") {
                ("traps", &[Trap])
            } else if message.starts_with(b"door") {
                ("doors", &[Door])
            } else if message.starts_with(b"both") {
                ("traps and doors", &[Trap, Door])
            } else if message.starts_with(b"TDE") {
                ("traps, doors & evil", &[Trap, Door, Evil])
            } else if message.starts_with(b"evil") {
                ("evil", &[Evil])
            } else if message.starts_with(b"obj") {
                ("objects", &[Obj])
            } else {
                return Self::Unhandled;
            };
        Self::Panels { note, marks }
    }
}

#[cfg(test)]
#[test]
fn detection_keeps_failure_precedence_and_ignores_stale_panel_marks() {
    use crate::borg_update::Detect::{Door, Evil, Trap};

    use DetectionMessage::*;
    assert_eq!(DetectionMessage::observe(b"lite", true, false), Failed);
    assert_eq!(DetectionMessage::observe(b"lite trailing", false, false), Lit);
    assert_eq!(DetectionMessage::observe(b"TDE", false, false), Unhandled);
    assert_eq!(
        DetectionMessage::observe(b"TDE trailing", false, true),
        Panels { note: "traps, doors & evil", marks: &[Trap, Door, Evil] },
    );
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InventoryPass {
    EquippedAndQuiver,
    Pack,
    Store,
}

pub(crate) const INVENTORY_READ_ORDER: [InventoryPass; 3] = [
    InventoryPass::EquippedAndQuiver,
    InventoryPass::Pack,
    InventoryPass::Store,
];

#[derive(Clone, Copy, Debug)]
pub(crate) struct PackExtent {
    pub pack_slots: i32,
    pub quiver_slots: i32,
}

impl PackExtent {
    pub(crate) fn first_tail_slot(self, mut empty: impl FnMut(usize) -> bool) -> Option<i32> {
        let open = self.pack_slots - self.quiver_slots;
        let mut slot = open - 1;
        while slot >= 0 && empty(slot as usize) {
            slot -= 1;
        }
        (slot + 1 < open).then_some(slot + 1)
    }
}

#[cfg(test)]
#[test]
fn pack_observation_reads_backwards_and_never_fills_an_earlier_hole() {
    let extent = PackExtent { pack_slots: 5, quiver_slots: 1 };
    let mut seen = Vec::new();
    let found = extent.first_tail_slot(|slot| {
        seen.push(slot);
        slot != 1
    });
    assert_eq!(found, Some(2));
    assert_eq!(seen, [3, 2, 1]);
    assert_eq!(extent.first_tail_slot(|_| false), None);
    assert_eq!(extent.first_tail_slot(|_| true), Some(0));
    assert_eq!(
        PackExtent { quiver_slots: 5, ..extent }.first_tail_slot(|_| panic!("pack read")),
        None,
    );
}

/// A reaction written by the engine message parser. No payload is consumed here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MessageKind {
    SelfEffect,
    DangerFeeling,
    TreasureFeeling,
    Quake,
    Hit,
    Miss,
    Afraid,
    Kill,
    Blink,
    Died,
    Pain,
    FearState,
    BoldState,
    Sleep,
    ConfusedState,
    HitBy,
    MissBy,
    Awake,
    Spell,
    Other,
}

impl MessageKind {
    pub(crate) fn observe(message: &[u8]) -> Self {
        if message.starts_with(b"SPELL_") {
            return Self::Spell;
        }
        let Some(colon) = message.iter().position(|&byte| byte == b':') else {
            return Self::Other;
        };
        match &message[..colon] {
            b"SELF" => Self::SelfEffect,
            b"FEELING_DANGER" => Self::DangerFeeling,
            b"FEELING_STUFF" => Self::TreasureFeeling,
            b"QUAKE" => Self::Quake,
            b"HIT" => Self::Hit,
            b"MISS" => Self::Miss,
            b"AFRAID" => Self::Afraid,
            b"KILL" => Self::Kill,
            b"BLINK" => Self::Blink,
            b"DIED" => Self::Died,
            b"PAIN" => Self::Pain,
            b"STATE__FEAR" => Self::FearState,
            b"STATE__BOLD" => Self::BoldState,
            b"STATE_SLEEP" => Self::Sleep,
            b"STATE_CONFUSED" => Self::ConfusedState,
            b"HIT_BY" => Self::HitBy,
            b"MISS_BY" => Self::MissBy,
            b"STATE_AWAKE" => Self::Awake,
            _ => Self::Other,
        }
    }
}

#[cfg(test)]
#[test]
fn message_kind_keeps_complete_prefixes_and_the_spell_exception() {
    assert_eq!(MessageKind::observe(b"HIT:it:details"), MessageKind::Hit);
    assert_eq!(MessageKind::observe(b"HIT_BY:it"), MessageKind::HitBy);
    assert_eq!(MessageKind::observe(b"HIT_BY"), MessageKind::Other);
    assert_eq!(MessageKind::observe(b"SPELL_"), MessageKind::Spell);
    assert_eq!(MessageKind::observe(b"STATE__FEAR:it"), MessageKind::FearState);
    assert_eq!(MessageKind::observe(b"STATE_FEAR:it"), MessageKind::Other);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LevelChange {
    Same,
    FromTown,
    BetweenLevels,
}

impl LevelChange {
    pub(crate) fn observe(previous: i32, current: i32) -> Self {
        if previous == current {
            Self::Same
        } else if previous == 0 {
            Self::FromTown
        } else {
            Self::BetweenLevels
        }
    }
}

pub(crate) fn can_check_rune_sea(x: i32, y: i32, width: i32, height: i32) -> bool {
    (15..=height - 15).contains(&y) && (50..=width - 50).contains(&x)
}

pub(crate) fn is_rune_sea(glyphs: i32) -> bool {
    glyphs == 24
}

pub(crate) fn corridor_open_cell(index: usize, floor_or_stairs: bool, visible: impl FnOnce() -> bool) -> bool {
    floor_or_stairs && (index <= 7 || visible())
}

#[cfg(test)]
#[test]
fn level_change_preserves_town_origin_and_corridor_visibility_order() {
    assert_eq!(LevelChange::observe(0, 0), LevelChange::Same);
    assert_eq!(LevelChange::observe(0, 1), LevelChange::FromTown);
    assert_eq!(LevelChange::observe(1, 0), LevelChange::BetweenLevels);
    assert!(can_check_rune_sea(50, 15, 198, 66));
    assert!(!can_check_rune_sea(49, 15, 198, 66));
    assert!(!is_rune_sea(23));
    assert!(is_rune_sea(24));
    assert!(corridor_open_cell(7, true, || panic!("near cell visibility read")));
    assert!(!corridor_open_cell(8, false, || panic!("wall visibility read")));
    assert!(corridor_open_cell(8, true, || true));
}

/// Observed live unique count and the depth order used by preparedness.
#[derive(Default)]
pub(crate) struct UniqueDepths {
    depth: [i32; 4],
    pub count: i32,
}

impl UniqueDepths {
    pub(crate) fn record(&mut self, depth: i32) {
        let previous = self.count;
        if previous < 4 {
            self.depth[previous as usize] = depth;
            if previous == 2 {
                self.depth[..3].sort_unstable();
            }
        } else if depth < self.depth[2] {
            self.depth[3] = depth;
            self.depth.sort_unstable();
        }
        self.count += 1;
    }

    pub(crate) fn hunted_depth(&self) -> i32 {
        match self.count {
            0 => 127,
            1 | 2 => self.depth[self.count as usize - 1],
            _ => self.depth[2],
        }
    }
}

#[cfg(test)]
#[test]
fn unique_observations_preserve_first_depths_and_the_unsorted_fourth() {
    let mut observation = UniqueDepths::default();
    assert_eq!(observation.hunted_depth(), 127);
    observation.record(54);
    assert_eq!(observation.hunted_depth(), 54);
    observation.record(60);
    assert_eq!(observation.hunted_depth(), 60);
    observation.record(29);
    assert_eq!(observation.hunted_depth(), 60);
    observation.record(3);
    assert_eq!(observation.hunted_depth(), 60);
    observation.record(55);
    assert_eq!(observation.hunted_depth(), 55);
    observation.record(28);
    assert_eq!(observation.hunted_depth(), 54);
    assert_eq!(observation.count, 6);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GridKnowledge {
    Keep,
    Observe { clear_ignore: bool },
}

impl GridKnowledge {
    pub(crate) fn read(has_feature: bool, in_view: bool, ignore: bool) -> Self {
        if has_feature && (in_view || !ignore) {
            Self::Observe { clear_ignore: in_view }
        } else {
            Self::Keep
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WallChange {
    Unchanged,
    Opened,
    Blocked,
}

impl WallChange {
    pub(crate) fn observe(old: bool, new: bool) -> Self {
        match (old, new) {
            (false, true) => Self::Blocked,
            (true, false) => Self::Opened,
            _ => Self::Unchanged,
        }
    }
}

/// Preserve what the display can support when monsters obscure objects.
pub(crate) struct ScreenEntity {
    pub object: bool,
    pub monster: bool,
}

impl ScreenEntity {
    pub(crate) fn observe(has_object: bool, has_monster: bool, mimic: bool) -> Self {
        Self { object: has_object || mimic, monster: has_monster && !mimic }
    }
}

#[cfg(test)]
#[test]
fn grid_knowledge_keeps_ignored_unseen_features_and_repairs_visible_ones() {
    assert_eq!(GridKnowledge::read(false, true, false), GridKnowledge::Keep);
    assert_eq!(GridKnowledge::read(true, false, true), GridKnowledge::Keep);
    assert_eq!(GridKnowledge::read(true, true, true), GridKnowledge::Observe { clear_ignore: true });
    assert_eq!(GridKnowledge::read(true, false, false), GridKnowledge::Observe { clear_ignore: false });
    let entity = ScreenEntity::observe(false, true, true);
    assert!(entity.object);
    assert!(!entity.monster);
    assert_eq!(WallChange::observe(false, true), WallChange::Blocked);
    assert_eq!(WallChange::observe(true, false), WallChange::Opened);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Nutrition {
    Weak,
    Hungry,
    Normal,
    Full,
    Gorged,
}

impl Nutrition {
    pub(crate) fn observe(food: i32, thresholds: (i32, i32, i32, i32)) -> Self {
        let (weak, hungry, full, max) = thresholds;
        if food < weak {
            Self::Weak
        } else if food < hungry {
            Self::Hungry
        } else if food < full {
            Self::Normal
        } else if food < max {
            Self::Full
        } else {
            Self::Gorged
        }
    }
}

pub(crate) fn experience_drained(exp: i32, maximum: i32, level: i32, depth: i32) -> bool {
    exp < maximum && (level != 50 || depth == 0)
}

pub(crate) fn observed_recall(current: i32, observed: i16) -> Option<i32> {
    match (current, observed) {
        (0, 0) => None,
        (0, started) => Some(i32::from(started) * 1000),
        (_, 0) => Some(0),
        _ => None,
    }
}

#[cfg(test)]
#[test]
fn player_observations_preserve_exact_food_and_recall_thresholds() {
    let thresholds = (1, 2, 5, 8);
    assert_eq!(Nutrition::observe(0, thresholds), Nutrition::Weak);
    assert_eq!(Nutrition::observe(1, thresholds), Nutrition::Hungry);
    assert_eq!(Nutrition::observe(2, thresholds), Nutrition::Normal);
    assert_eq!(Nutrition::observe(5, thresholds), Nutrition::Full);
    assert_eq!(Nutrition::observe(8, thresholds), Nutrition::Gorged);
    assert!(experience_drained(1, 2, 50, 0));
    assert!(!experience_drained(1, 2, 50, 1));
    assert!(experience_drained(1, 2, 49, 1));
    assert_eq!(observed_recall(0, 4), Some(4000));
    assert_eq!(observed_recall(2000, 4), None);
    assert_eq!(observed_recall(2000, 0), Some(0));
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WareRead {
    Home,
    LegacyStore,
    PublicQuote,
}

impl WareRead {
    pub(crate) fn observe(home: bool, live_town: bool) -> Self {
        match (home, live_town) {
            (true, _) => Self::Home,
            (false, false) => Self::LegacyStore,
            (false, true) => Self::PublicQuote,
        }
    }

    pub(crate) fn in_store(self) -> bool {
        self != Self::Home
    }
}
