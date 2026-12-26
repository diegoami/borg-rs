//! The Borg's knowledge of the game (Track O, O7): what it knows of the
//! game without asking the engine.
//!
//! Two parts:
//!
//! * the game's static facts, copied from the engine once, the first time
//!   the Borg is entered ([`Knowledge`], [`load`]): the game's constants
//!   (`z_info`), the direction tables, the monster races and the object
//!   kinds and bases (what the game data fixes of them: not a race's
//!   `cur_num`/`max_num` or a kind's `aware`/`ignore`/`everseen`, which
//!   change while the game runs). The game never changes them once
//!   its data is loaded, so a copy reads the same values the engine would;
//!   a test installs its own table ([`install`]);
//! * the game's formulas the Borg computes itself:
//! transcriptions of C functions that read nothing of the game (`distance`,
//! `flag_has`, `flag_next`, `modify_stat_value`), moved here from the engine
//! boundary (`engine.rs`) unchanged, so that decision code that uses them
//! does not depend on the engine and runs in tests without it.

use crate::borg_types::{Dir, KindIdx, RaceIdx};
use std::cell::Cell;
use std::ffi::{CStr, CString};

use crate::headers::init_h::angband_constants;
use crate::headers::z_type_h::loc;

/// The game's static facts the Borg reads.
#[derive(Clone)]
pub struct Knowledge {
    /// The game's constants (`z_info`).
    pub z: angband_constants,
    /// `ddx[dir]`, `ddy[dir]` (cave.c): the offsets of keypad direction
    /// `dir` (0..9).
    pub ddx: [i16; 10],
    pub ddy: [i16; 10],
    /// `ddd[i]`: the keypad directions in `ddx_ddd` order (and 5).
    pub ddd: [i16; 9],
    /// `ddx_ddd[i]`, `ddy_ddd[i]`: the offsets of the 8 directions (and 0).
    pub ddx_ddd: [i16; 9],
    pub ddy_ddd: [i16; 9],
    /// The monster races (`r_info`), indexed by `ridx`.
    pub races: Vec<Race>,
    /// The object kinds (`k_info`), indexed by `kidx`.
    pub kinds: Vec<Kind>,
    /// `kb_info[tval].max_stack`, indexed by tval (`TV_MAX` entries).
    pub base_max_stack: Vec<i32>,
    /// The game's constant tables: `adj_dex_safe`, `adj_str_hold`,
    /// `adj_str_blow` (player-calcs.c), `extract_energy` (game-world.c),
    /// `get_angle_to_grid` (generate.c).
    pub adj_dex_safe: [i32; 38],
    pub adj_str_hold: [i32; 38],
    pub adj_str_blow: [i32; 38],
    pub extract_energy: [u8; 200],
    pub angle_to_grid: [[u8; 41]; 41],
    /// `(PY_FOOD_WEAK, PY_FOOD_HUNGRY, PY_FOOD_FULL, PY_FOOD_MAX)`
    /// (player-timed.c, set when the game data is loaded).
    pub food_levels: (i32, i32, i32, i32),
    /// `(slays[i].race_flag, slays[i].multiplier)` for `i < slay_max`.
    pub slays: Vec<(i32, i32)>,
    /// `(brands[i].resist_flag, brands[i].vuln_flag, brands[i].multiplier)`
    /// for `i < brand_max`.
    pub brands: Vec<(i32, i32, i32)>,
    /// `curses[i].name` for `i < curse_max` (`None` for NULL).
    pub curse_names: Vec<Option<Vec<u8>>>,
    /// `feat_is_shop(feat)` and `f_info[feat].shopnum`, for `feat < FEAT_MAX`.
    pub feat_shop: Vec<bool>,
    pub feat_shopnum: Vec<u8>,
    /// `f_info[stores[store].feat].name` for `store < store_max`.
    pub store_feat_names: Vec<Vec<u8>>,
    /// The player races (`races`), indexed by `ridx`.
    pub player_races: Vec<PlayerRace>,
    /// The player classes (`classes`), indexed by `cidx`.
    pub classes: Vec<PlayerClass>,
}

/// What the game data fixes of a player race (`struct player_race`): the
/// fields the Borg reads.
#[derive(Clone, Debug, Default)]
pub struct PlayerRace {
    pub ridx: crate::borg_types::PlayerRaceIdx,
    pub r_adj: [i32; 5],
    pub r_skills: [i32; 10],
    pub infra: i32,
    /// `el_info[elem].res_level`
    pub res_level: Vec<i16>,
}

/// What the game data fixes of a player class (`struct player_class`):
/// the fields the Borg reads, and its magic.
#[derive(Clone, Debug, Default)]
pub struct PlayerClass {
    pub cidx: crate::borg_types::ClassIdx,
    /// `name` (bytes up to the NUL)
    pub name: Vec<u8>,
    pub c_adj: [i32; 5],
    pub c_skills: [i32; 10],
    pub x_skills: [i32; 10],
    pub max_attacks: i32,
    pub min_weight: i32,
    pub att_multiply: i32,
    /// `magic.spell_first`, `magic.spell_weight`, `magic.total_spells`
    pub spell_first: i32,
    pub spell_weight: i32,
    pub total_spells: i32,
    /// `magic.books[0..num_books]`
    pub books: Vec<ClassBook>,
}

/// A class book (`struct class_book`) and its spells.
#[derive(Clone, Debug, Default)]
pub struct ClassBook {
    pub tval: i32,
    pub sval: i32,
    pub dungeon: bool,
    pub num_spells: i32,
    /// `spells[0..num_spells]`
    pub spells: Vec<ClassSpell>,
}

/// A class spell (`struct class_spell`): the fields the Borg reads.
#[derive(Clone, Debug, Default)]
pub struct ClassSpell {
    /// `name` (bytes up to the NUL)
    pub name: Vec<u8>,
    pub sidx: crate::borg_types::SpellIdx,
    pub bidx: crate::borg_types::BookIdx,
    pub slevel: i32,
    pub smana: i32,
    pub sfail: i32,
    /// `realm->stat` (`None` for a NULL realm)
    pub realm_stat: Option<i32>,
    /// The `index` of each effect in `effect`, in list order.
    pub effects: Vec<u16>,
    /// The effects with their dice (see `EffectEntry`), in list order.
    pub effect_list: Vec<EffectEntry>,
}

/// An effect (`struct effect`) with what the game data fixes of its dice.
#[derive(Clone, Debug, Default)]
pub struct EffectEntry {
    pub index: crate::borg_types::EffectIdx,
    pub subtype: i32,
    pub other: i32,
    pub dice: Dice,
}

/// An effect's dice (`dice_t`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Dice {
    /// no dice (`effect->dice` is NULL)
    #[default]
    None,
    /// dice without expressions: `dice_random_value` always gives this
    Fixed(RandomValue),
    /// dice with an expression: the value depends on the player, so it is
    /// one of the live game values (`GameView`)
    Expression,
}

/// `random_value` (z-rand.h).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RandomValue {
    pub base: i32,
    pub dice: i32,
    pub sides: i32,
    pub m_bonus: i32,
}

/// `MAX_RAND_DEPTH` (z-rand.h).
const MAX_RAND_DEPTH: i32 = 128;

/// `randcalc(v, level, AVERAGE)` (z-rand.c): `v.base + damcalc(v.dice,
/// v.sides, AVERAGE) + m_bonus_calc(v.m_bonus, level, AVERAGE)`, where
/// `damcalc` gives `num * (sides + 1) / 2` and `m_bonus_calc` (an
/// `int16_t`) gives `max * level / MAX_RAND_DEPTH`. C's `int` arithmetic
/// wraps here as it does on the engine's targets.
pub fn randcalc_average(v: RandomValue, level: i32) -> i32 {
    let dmg = v.dice.wrapping_mul(v.sides.wrapping_add(1)) / 2;
    let bonus = (v.m_bonus.wrapping_mul(level) / MAX_RAND_DEPTH) as i16;
    v.base.wrapping_add(dmg).wrapping_add(i32::from(bonus))
}

/// The average magnitude of each effect of a list, as the engine's
/// `dice_evaluate(dice, level, AVERAGE, ...)` gives it (0 without dice),
/// except that a timed decrease with `other > 0` is `player->timed[subtype]
/// / other`. `live` holds the values of the dice with expressions, in list
/// order; `timed` reads `player->timed`.
pub fn effect_values(list: &[EffectEntry], live: &[RandomValue], level: i32, timed: impl Fn(crate::borg_types::TmdIdx) -> i16) -> Vec<(u16, i32, i64)> {
    let mut live = live.iter();
    list.iter()
        .map(|e| {
            let mut amount = match e.dice {
                Dice::None => 0,
                Dice::Fixed(v) => randcalc_average(v, level),
                Dice::Expression => randcalc_average(*live.next().expect("borg-rs: a live dice value is missing"), level),
            };
            if u32::from(e.index) == crate::headers::list_effects_h::EF_TIMED_DEC && e.other > 0 {
                amount = i32::from(timed(crate::borg_types::TmdIdx(e.subtype as u32))) / e.other;
            }
            (e.index.0, e.subtype, i64::from(amount))
        })
        .collect()
}

impl PlayerClass {
    /// `magic.num_books`
    pub fn num_books(&self) -> i32 {
        self.books.len() as i32
    }

    /// `magic.books[book]` (panics for a book the class does not have).
    pub fn book(&self, book: crate::borg_types::BookIdx) -> &ClassBook {
        assert!(book.0 >= 0 && book.ix() < self.books.len(), "class book index out of range");
        &self.books[book.ix()]
    }

    /// `magic.books[book].spells[n]`.
    pub fn book_spell(&self, book: crate::borg_types::BookIdx, n: i32) -> &ClassSpell {
        let b = self.book(book);
        assert!(n >= 0 && (n as usize) < b.spells.len(), "book spell index out of range");
        &b.spells[n as usize]
    }

    /// `spell_by_index(p, index)` (player-spell.c) for a player of this
    /// class: the spell with this index counting through the books, or
    /// `None` where C returns NULL.
    pub fn spell_by_index(&self, sidx: crate::borg_types::SpellIdx) -> Option<&ClassSpell> {
        let index = sidx.0;
        if index < 0 || index >= self.total_spells {
            return None;
        }
        let (mut book, mut count) = (0usize, 0i32);
        while count + self.books[book].num_spells - 1 < index {
            count += self.books[book].num_spells;
            book += 1;
        }
        Some(&self.books[book].spells[(index - count) as usize])
    }

    /// `obj_kind_can_browse(kind)` (obj-util.c) for a player of this class:
    /// one of the class's books has the kind's tval and sval.
    pub fn can_browse(&self, tval: i32, sval: i32) -> bool {
        self.books.iter().any(|b| tval == b.tval && sval == b.sval)
    }
}

/// `feat_is_shop(feat)` (cave.c): the terrain is a shop entrance.
pub fn feat_is_shop(feat: i32) -> bool {
    let t = &know().feat_shop;
    assert!(feat >= 0 && (feat as usize) < t.len(), "feature out of range");
    t[feat as usize]
}

/// `f_info[feat].shopnum`.
pub fn feat_shopnum(feat: usize) -> u8 {
    let t = &know().feat_shopnum;
    assert!(feat < t.len(), "feature out of range");
    t[feat]
}

/// `f_info[stores[store].feat].name` (bytes up to the NUL).
pub fn store_feat_name(store: usize) -> Vec<u8> {
    let t = &know().store_feat_names;
    assert!(store < t.len(), "store index out of range");
    t[store].clone()
}

/// `classes[cidx]` (panics for a class the game does not have).
pub fn class(cidx: crate::borg_types::ClassIdx) -> &'static PlayerClass {
    let classes = &know().classes;
    assert!(cidx.ix() < classes.len(), "class {cidx} out of range");
    &classes[cidx.ix()]
}

/// `player_id2class(id)->name` (panics where C would read through NULL).
pub fn class_name_by_id(id: u32) -> &'static [u8] {
    &class(crate::borg_types::ClassIdx(id)).name
}

/// The `cidx` of the first class in the `classes` list whose name equals
/// `name` ignoring ASCII case (`my_stricmp`), or -1.
pub fn find_class(name: &[u8]) -> i32 {
    know().classes.iter().find(|c| c.name.eq_ignore_ascii_case(name)).map_or(-1, |c| c.cidx.0 as i32)
}

/// `races[ridx]` (the player race; panics for a race the game does not have).
pub fn player_race(ridx: crate::borg_types::PlayerRaceIdx) -> &'static PlayerRace {
    let races = &know().player_races;
    assert!(ridx.ix() < races.len(), "player race {ridx} out of range");
    &races[ridx.ix()]
}

/// What the game data fixes of an object kind (`k_info[kidx]`): the
/// fields of `struct object_kind` the Borg reads, without `aware`,
/// `ignore`, `tried` and `everseen`, which change while the game runs.
#[derive(Clone, Debug, Default)]
pub struct Kind {
    pub kidx: KindIdx,
    pub tval: i32,
    pub sval: i32,
    pub dd: i32,
    pub ds: i32,
    pub cost: i32,
    pub d_attr: u8,
    pub d_char: i32,
    pub flags: [u8; 5],
    pub kind_flags: [u8; 2],
    /// `name` (`None` for NULL)
    pub name: Option<CString>,
    /// `base->name` (`None` for a NULL base)
    pub base_name: Option<Vec<u8>>,
    /// `base->max_stack` (`None` for a NULL base)
    pub base_max_stack: Option<i32>,
    /// `flavor != NULL`
    pub has_flavor: bool,
    /// `tval_is_book_k(kind)`
    pub is_book: bool,
    /// The effects as `(index, subtype)`, in list order.
    pub effects: Vec<(u16, i32)>,
    /// The effects with their dice (see `EffectEntry`), in list order.
    pub effect_list: Vec<EffectEntry>,
    /// `randcalc(pval, 0, AVERAGE)`
    pub pval_average: i32,
    /// `randcalc(charge, 0, AVERAGE)`
    pub charge_average: i32,
    /// `randcalc(time, 0, AVERAGE)`: the rod's recharge time
    pub recharge_average: i32,
}

/// What the game data fixes of a monster race (`r_info[r_idx]`): the
/// fields of `struct monster_race` the Borg reads, without `cur_num` and
/// `max_num`, which change while the game runs.
#[derive(Clone, Debug, Default)]
pub struct Race {
    pub ridx: RaceIdx,
    /// `name` (`None` for NULL)
    pub name: Option<CString>,
    /// `plural` (`None` for NULL)
    pub plural: Option<Vec<u8>>,
    pub generated_plural: Option<Vec<u8>>,
    /// `base->name` (`None` for a NULL base or name)
    pub base_name: Option<Vec<u8>>,
    pub ac: i32,
    pub sleep: i32,
    pub speed: i32,
    pub light: i32,
    pub freq_innate: i32,
    pub freq_spell: i32,
    pub spell_power: i32,
    pub flags: [u8; 11],
    pub spell_flags: [u8; 12],
    pub level: i32,
    pub rarity: i32,
    pub d_attr: u8,
    pub d_char: i32,
    /// `friends != NULL || friends_base != NULL`
    pub has_friends: bool,
    /// `blow[k]` for `k < z_info->mon_blows_max` (`None` for a NULL blow
    /// array)
    pub blows: Option<Vec<RaceBlow>>,
}

/// One blow of a monster race (`r_info[r_idx].blow[k]`).
#[derive(Clone, Debug, Default)]
pub struct RaceBlow {
    /// `method != NULL`
    pub has_method: bool,
    /// `effect != NULL`
    pub has_effect: bool,
    /// `effect->name`, `None` for a NULL effect or name
    pub effect_name: Option<CString>,
    /// `dice.dice`
    pub dice: i32,
    /// `dice.sides`
    pub sides: i32,
}

/// A blow with a method, as the Borg's danger reads it.
#[derive(Clone, Copy)]
pub struct Blow {
    /// `effect->name`
    pub effect_name: &'static CStr,
    /// `dice.dice`
    pub dice: i32,
    /// `dice.sides`
    pub sides: i32,
}

thread_local! {
    /// The table of this thread (the Borg runs on the engine thread only;
    /// a test thread installs its own). Kept for the life of the process.
    static KNOWLEDGE: Cell<Option<&'static Knowledge>> = const { Cell::new(None) };
}

/// Load the table from the engine (`read`), once: later calls keep the
/// first table.
pub(crate) fn load(read: impl FnOnce() -> Knowledge) {
    KNOWLEDGE.with(|k| {
        if k.get().is_none() {
            k.set(Some(Box::leak(Box::new(read()))));
        }
    });
}

/// Install a table (a test's); false if one is already installed.
#[allow(dead_code)]
pub(crate) fn install(table: Knowledge) -> bool {
    let mut installed = false;
    load(|| {
        installed = true;
        table
    });
    installed
}

/// The table for engine-free tests: the game's constants that the Borg
/// reads, as `lib/gamedata/constants.txt` sets them, and the direction
/// tables of cave.c. Installed on the test's thread (a no-op if it has one).
#[cfg(test)]
pub(crate) fn for_tests() {
    install(for_tests_table());
}

/// The table `for_tests` installs, for a test that adds to it first.
#[cfg(test)]
pub(crate) fn for_tests_table() -> Knowledge {
    Knowledge {
        z: crate::engine::constants_for_tests(),
        ddx: [0, -1, 0, 1, -1, 0, 1, -1, 0, 1],
        ddy: [0, 1, 1, 1, 0, 0, 0, -1, -1, -1],
        ddd: [2, 8, 6, 4, 3, 1, 9, 7, 5],
        ddx_ddd: [0, 0, 1, -1, 1, -1, 1, -1, 0],
        ddy_ddd: [1, -1, 0, 0, 1, 1, -1, -1, 0],
        races: Vec::new(),
        kinds: Vec::new(),
        base_max_stack: Vec::new(),
        adj_dex_safe: [0; 38],
        adj_str_hold: [0; 38],
        adj_str_blow: [0; 38],
        extract_energy: [0; 200],
        angle_to_grid: [[0; 41]; 41],
        food_levels: (0, 0, 0, 0),
        slays: Vec::new(),
        brands: Vec::new(),
        curse_names: Vec::new(),
        feat_shop: Vec::new(),
        feat_shopnum: Vec::new(),
        store_feat_names: Vec::new(),
        player_races: Vec::new(),
        classes: Vec::new(),
    }
}

/// The table. Panics before it is loaded.
pub fn know() -> &'static Knowledge {
    KNOWLEDGE.with(Cell::get).expect("borg-rs: the knowledge table is not loaded")
}

/// The game's constants (`z_info`).
pub fn z_info() -> &'static angband_constants {
    &know().z
}

/// `z_info->r_max`: the number of monster races.
pub fn r_max() -> usize {
    know().races.len()
}

/// `r_info[r_idx]` (panics for `r_idx >= r_max`).
pub fn race(r_idx: RaceIdx) -> &'static Race {
    let races = &know().races;
    assert!(r_idx.ix() < races.len(), "monster race {r_idx} out of range");
    &races[r_idx.ix()]
}

/// `r_info[r_idx].name` (bytes up to the NUL).
pub fn race_name(r_idx: RaceIdx) -> &'static [u8] {
    race_name_cstr(r_idx).to_bytes()
}

/// `r_info[r_idx].name` as a C string.
pub fn race_name_cstr(r_idx: RaceIdx) -> &'static CStr {
    race(r_idx).name.as_deref().unwrap_or_else(|| panic!("race {r_idx} has no name"))
}

/// `r_info[r_idx].plural` (bytes up to the NUL), `None` for NULL.
pub fn race_plural(r_idx: RaceIdx) -> Option<&'static [u8]> {
    race(r_idx).plural.as_deref()
}

/// `r_info[r_idx].base->name` (bytes up to the NUL).
pub fn race_base_name(r_idx: RaceIdx) -> &'static [u8] {
    race(r_idx).base_name.as_deref().unwrap_or_else(|| panic!("race {r_idx} has no base or base name"))
}

/// `rf_has(r_info[r_idx].flags, flag)`.
pub fn race_flag_has(r_idx: RaceIdx, flag: u32) -> bool {
    // The flag is checked against the RF_SIZE-byte array by `flag_has`
    // (as the `int` C gets: a value past `i32::MAX` is negative and
    // panics).
    flag_has(&race(r_idx).flags, flag as i32)
}

/// `r_info[r_idx].blow[k]` for `k < z_info->mon_blows_max`, or `None` when
/// the blow has no method (the end of the race's blows).
pub fn race_blow(r_idx: RaceIdx, k: usize) -> Option<Blow> {
    assert!(k < usize::from(z_info().mon_blows_max));
    let b = &blows(r_idx)[k];
    if !b.has_method {
        return None;
    }
    assert!(b.has_effect, "race {r_idx} blow {k} has no effect");
    let name = b.effect_name.as_deref().unwrap_or_else(|| panic!("race {r_idx} blow {k} effect has no name"));
    Some(Blow { effect_name: name, dice: b.dice, sides: b.sides })
}

/// `r_info[r_idx].blow[k].effect->name` (bytes), or `None` when the blow
/// has no effect (`effect == NULL`), for `k < z_info->mon_blows_max`. Unlike
/// `race_blow` this does not look at the method (borg-fight-attack.c tests
/// only the effect).
pub fn race_blow_effect_name(r_idx: RaceIdx, k: usize) -> Option<&'static [u8]> {
    assert!(k < usize::from(z_info().mon_blows_max));
    let b = &blows(r_idx)[k];
    if !b.has_effect {
        return None;
    }
    let name = b.effect_name.as_deref().unwrap_or_else(|| panic!("race {r_idx} blow {k} effect has no name"));
    Some(name.to_bytes())
}

/// The blow array of a race (panics for a NULL array).
fn blows(r_idx: RaceIdx) -> &'static [RaceBlow] {
    race(r_idx).blows.as_deref().unwrap_or_else(|| panic!("race {r_idx} has no blow array"))
}

/// `z_info->k_max`: the number of object kinds.
pub fn k_max() -> usize {
    know().kinds.len()
}

/// `k_info[kidx]` (panics for `kidx >= k_max`).
pub fn kind(kidx: KindIdx) -> &'static Kind {
    let kinds = &know().kinds;
    assert!(kidx.ix() < kinds.len(), "object kind {kidx} out of range");
    &kinds[kidx.ix()]
}

/// `k_info[kidx].name` (bytes up to the NUL).
pub fn kind_name(kidx: KindIdx) -> &'static [u8] {
    kind(kidx).name.as_deref().unwrap_or_else(|| panic!("kind {kidx} has no name")).to_bytes()
}

/// `k_info[kidx].name` as `%s` prints it (NULL prints as "").
pub fn kind_name_or_empty(kidx: KindIdx) -> &'static [u8] {
    kind(kidx).name.as_deref().map_or(b"", CStr::to_bytes)
}

/// `k_info[kind].base->max_stack`: how many objects of this kind fit in
/// one stack (panics for a kind without a base, where C would read
/// through NULL).
pub fn kind_max_stack(kidx: KindIdx) -> i32 {
    kind(kidx).base_max_stack.unwrap_or_else(|| panic!("k_info[{kidx}] has no base"))
}

/// `k_info[kidx].base->name`, `None` for a NULL base.
pub fn kind_base_name(kidx: KindIdx) -> Option<&'static [u8]> {
    kind(kidx).base_name.as_deref()
}

/// `tval_is_book_k(&k_info[kidx])`.
pub fn tval_is_book_k(kidx: KindIdx) -> bool {
    kind(kidx).is_book
}

/// The effects of `k_info[kind]` as `(index, subtype)`, in list order.
pub fn kind_effects(kidx: KindIdx) -> Vec<(u16, i32)> {
    kind(kidx).effects.clone()
}

/// `randcalc(k_info[kind].charge, 0, AVERAGE)`.
pub fn kind_charge_average(kidx: KindIdx) -> i32 {
    kind(kidx).charge_average
}

/// Loaded rod cooldown (`randcalc(k_info[kind].time, 0, AVERAGE)`).
pub fn kind_recharge_average(kidx: KindIdx) -> i32 {
    kind(kidx).recharge_average
}

/// `kb_info[tval].max_stack`.
pub fn base_max_stack(tval: usize) -> i32 {
    know().base_max_stack[tval]
}

/// `adj_dex_safe[i]` (player-calcs.c); panics out of range.
pub fn adj_dex_safe(i: usize) -> i32 {
    know().adj_dex_safe[i]
}

/// `adj_str_hold[i]` (player-calcs.c); panics out of range.
pub fn adj_str_hold(i: usize) -> i32 {
    know().adj_str_hold[i]
}

/// `adj_str_blow[i]` (player-calcs.c); panics out of range.
pub fn adj_str_blow(i: usize) -> i32 {
    know().adj_str_blow[i]
}

/// `extract_energy[speed]` (game-world.c); panics out of range.
pub fn extract_energy(speed: usize) -> u8 {
    know().extract_energy[speed]
}

/// `get_angle_to_grid` (generate.c) for a grid at offset `d` from the
/// origin: the table is centred on [20][20]; panics out of range.
pub fn get_angle_to_grid(d: crate::headers::z_type_h::loc) -> u8 {
    know().angle_to_grid[(d.y + 20) as usize][(d.x + 20) as usize]
}

/// The food levels of player-timed.c: (`PY_FOOD_WEAK`, `PY_FOOD_HUNGRY`,
/// `PY_FOOD_FULL`, `PY_FOOD_MAX`).
pub fn py_food_levels() -> (i32, i32, i32, i32) {
    know().food_levels
}

/// `(slays[i].race_flag, slays[i].multiplier)` (i < slay_max).
pub fn slay_race_flag_multiplier(i: usize) -> (i32, i32) {
    let slays = &know().slays;
    assert!(i < slays.len(), "slay index out of range");
    slays[i]
}

/// `(brands[i].resist_flag, brands[i].vuln_flag, brands[i].multiplier)`
/// (i < brand_max).
pub fn brand_resist_vuln_multiplier(i: usize) -> (i32, i32, i32) {
    let brands = &know().brands;
    assert!(i < brands.len(), "brand index out of range");
    brands[i]
}

/// `curses[i].name` (i < curse_max; panics where C would read NULL).
pub fn curse_name(i: usize) -> &'static [u8] {
    let names = &know().curse_names;
    assert!(i < names.len(), "curse index out of range");
    names[i].as_deref().unwrap_or_else(|| panic!("curse {i} has no name"))
}

/// `ddx_ddd[i]` (cave.c): the x offsets of the 8 directions (and 0).
pub fn ddx_ddd(i: usize) -> i16 {
    know().ddx_ddd[i]
}

/// `ddy_ddd[i]` (cave.c): the y offsets of the 8 directions (and 0).
pub fn ddy_ddd(i: usize) -> i16 {
    know().ddy_ddd[i]
}

/// `ddd[i]` (cave.c): the keypad directions in `ddx_ddd` order (and 5).
pub fn ddd(i: usize) -> Dir {
    Dir(i32::from(know().ddd[i]))
}

/// `ddx[dir]` (cave.c): the x offset of keypad direction `dir` (0..9).
pub fn ddx(dir: Dir) -> i16 {
    know().ddx[dir.0 as usize]
}

/// `ddy[dir]` (cave.c): the y offset of keypad direction `dir` (0..9).
pub fn ddy(dir: Dir) -> i16 {
    know().ddy[dir.0 as usize]
}

/// `distance(grid1, grid2)` (cave-view.c): the game's approximate
/// distance, `max(ay, ax) + min(ay, ax) / 2`. Computed here exactly as C
/// does; panics where C's `int` arithmetic would overflow (`grid2 - grid1`
/// or `abs` of `INT_MIN`, or the final sum), which C leaves undefined.
pub fn distance(grid1: loc, grid2: loc) -> i32 {
    let abs_diff = |a: i32, b: i32| {
        b.checked_sub(a).and_then(i32::checked_abs).expect("distance: coordinate difference overflows int")
    };
    let ay = abs_diff(grid1.y, grid2.y);
    let ax = abs_diff(grid1.x, grid2.x);
    let r = if ay > ax { ay.checked_add(ax >> 1) } else { ax.checked_add(ay >> 1) };
    r.expect("distance: result overflows int")
}

/// `FLAG_END` (z-bitflag.h): no flag.
pub const FLAG_END: i32 = 0;

/// `FLAG_START` (z-bitflag.h): the first flag.
pub const FLAG_START: i32 = 1;

/// The precondition of C's `flag_has(flags, size, flag)` with
/// `size = size_bytes`: `flag` is `FLAG_END` (C returns false before it
/// reads anything) or a flag whose byte `FLAG_OFFSET(flag)` is below the
/// size. C only `assert`s the upper bound, and the engine is built with
/// `-DNDEBUG`; a negative flag gives a huge `size_t` offset. Panics
/// otherwise (C would read outside the array).
pub(crate) fn check_flag_has(size_bytes: usize, flag: i32) {
    assert!(
        flag == FLAG_END || (flag >= FLAG_START && ((flag - FLAG_START) as usize) / 8 < size_bytes),
        "flag {flag} out of range for a {size_bytes}-byte flag set"
    );
}

/// `flag_has(flags, size, flag)` (z-bitflag.c) on a whole flag array; the
/// function behind `of_has`, `kf_has`, `rf_has` and friends. `FLAG_END`
/// (0) gives false, as in C; a flag outside the array panics (see
/// `check_flag_has`). A transcription of the C function (no FFI call, so
/// it is testable without the engine): for a checked flag it reads the
/// same byte and bit (`FLAG_OFFSET`, `FLAG_BINARY`).
pub fn flag_has(flags: &[u8], flag: i32) -> bool {
    check_flag_has(flags.len(), flag);
    if flag == FLAG_END {
        return false;
    }
    let f = (flag - FLAG_START) as usize;
    flags[f / 8] & (1 << (f % 8)) != 0
}

/// `flag_next(flags, size, flag)` (z-bitflag.c) on a whole flag array: the
/// first set flag from `flag` on, or `FLAG_END` (0). Panics for
/// `flag < FLAG_START`: C reads before the array there (for `FLAG_END`,
/// which its comment says starts at the beginning, `FLAG_OFFSET(0)` is
/// `SIZE_MAX / 8` stored in an `int`, i.e. -1). A start past the last flag
/// reads nothing and gives `FLAG_END`, as in C.
///
/// A transcription of the C loop (no FFI call): `for (f = flag; f <
/// FLAG_MAX(size); f++) if (flags[FLAG_OFFSET(f)] & FLAG_BINARY(f)) return
/// f;`. From `flag >= FLAG_START` every offset is inside the array.
pub fn flag_next(flags: &[u8], flag: i32) -> i32 {
    assert!(flag >= FLAG_START, "flag_next from flag {flag} (before FLAG_START)");
    // C's `FLAG_MAX(size)` is an `int`.
    assert!(flags.len() <= (i32::MAX as usize - 1) / 8, "flag set too large");
    let max_flags = (flags.len() * 8) as i32 + FLAG_START;
    (flag..max_flags)
        .find(|&f| {
            let f0 = (f - FLAG_START) as usize;
            flags[f0 / 8] & (1 << (f0 % 8)) != 0
        })
        .unwrap_or(FLAG_END)
}

/// `modify_stat_value(value, amount)` (player-util.c): a stat value
/// raised or lowered by `amount` points.
pub fn modify_stat_value(value: i32, amount: i32) -> i16 {
    // player-util.c, step by step as C does it; panics where C's `int`
    // arithmetic would overflow (`value += 10` past INT_MAX, `0 - amount`
    // for INT_MIN), which C leaves undefined.
    let mut value = value;
    if amount > 0 {
        for _ in 0..amount {
            if value < 18 {
                value += 1;
            } else {
                value = value.checked_add(10).expect("modify_stat_value: value overflows int");
            }
        }
    } else if amount < 0 {
        let n = 0i32.checked_sub(amount).expect("modify_stat_value: -amount overflows int");
        for _ in 0..n {
            if value >= 18 + 10 {
                value -= 10;
            } else if value > 18 {
                value = 18;
            } else if value > 3 {
                value -= 1;
            }
        }
    }
    // `return (value);` from an int to `int16_t`: gcc keeps the low 16 bits
    value as i16
}

#[cfg(test)]
mod tests {
    //! `flag_has`/`flag_next` need no engine: these are the boundaries of
    //! review finding 2 (docs/SELF-REVIEW.md F2).
    use super::*;

    fn book(tval: i32, sval: i32, spells: &[i32]) -> ClassBook {
        ClassBook {
            tval,
            sval,
            dungeon: false,
            num_spells: spells.len() as i32,
            spells: spells.iter().map(|&sidx| ClassSpell { sidx: crate::borg_types::SpellIdx(sidx), ..Default::default() }).collect(),
        }
    }

    #[test]
    fn spell_by_index_counts_through_the_books() {
        // player-spell.c: spell_by_index walks the books, counting spells.
        let c = PlayerClass { total_spells: 5, books: vec![book(90, 1, &[0, 1]), book(90, 2, &[2, 3, 4])], ..Default::default() };
        assert_eq!(c.spell_by_index(crate::borg_types::SpellIdx(-1)).map(|s| s.sidx), None);
        assert_eq!(c.spell_by_index(crate::borg_types::SpellIdx(0)).map(|s| s.sidx), Some(crate::borg_types::SpellIdx(0)));
        assert_eq!(c.spell_by_index(crate::borg_types::SpellIdx(1)).map(|s| s.sidx), Some(crate::borg_types::SpellIdx(1)));
        assert_eq!(c.spell_by_index(crate::borg_types::SpellIdx(2)).map(|s| s.sidx), Some(crate::borg_types::SpellIdx(2)));
        assert_eq!(c.spell_by_index(crate::borg_types::SpellIdx(4)).map(|s| s.sidx), Some(crate::borg_types::SpellIdx(4)));
        assert_eq!(c.spell_by_index(crate::borg_types::SpellIdx(5)).map(|s| s.sidx), None);
        // obj_kind_can_browse: the tval and sval of one of the books
        assert!(c.can_browse(90, 2));
        assert!(!c.can_browse(90, 3));
        assert!(!c.can_browse(91, 1));
    }

    #[test]
    fn randcalc_average_follows_z_rand() {
        let v = |base, dice, sides, m_bonus| RandomValue { base, dice, sides, m_bonus };
        // base + num * (sides + 1) / 2 + m_bonus * level / MAX_RAND_DEPTH
        assert_eq!(randcalc_average(v(5, 3, 6, 0), 40), 5 + 10);
        assert_eq!(randcalc_average(v(0, 1, 4, 0), 0), 2);
        assert_eq!(randcalc_average(v(0, 0, 0, 10), 64), 5);
        assert_eq!(randcalc_average(v(0, 0, 0, 10), 127), 9);
        // C's division truncates toward zero
        assert_eq!(randcalc_average(v(0, 0, 0, -10), 13), -1);
        assert_eq!(randcalc_average(v(-3, 2, 3, 0), 0), -3 + 4);
    }

    #[test]
    fn effect_values_take_live_dice_in_order() {
        let e = |index: u32, subtype, other, dice| EffectEntry { index: crate::borg_types::EffectIdx(index as u16), subtype, other, dice };
        let fixed = Dice::Fixed(RandomValue { base: 10, dice: 0, sides: 0, m_bonus: 0 });
        let list = [
            e(1, 0, 0, Dice::None),
            e(2, 0, 0, fixed),
            e(3, 0, 0, Dice::Expression),
            e(4, 0, 0, Dice::Expression),
            // a timed decrease with `other` reads the player's timed effect
            e(crate::headers::list_effects_h::EF_TIMED_DEC, 7, 2, fixed),
        ];
        let live = [RandomValue { base: 30, ..Default::default() }, RandomValue { base: 0, dice: 2, sides: 5, m_bonus: 0 }];
        let got = effect_values(&list, &live, 0, |t| if t == crate::borg_types::TmdIdx(7) { 9 } else { 0 });
        let amounts: Vec<i64> = got.iter().map(|g| g.2).collect();
        assert_eq!(amounts, [0, 10, 30, 6, 4]);
        assert_eq!(got[4].1, 7);
    }

    #[test]
    fn find_class_ignores_case() {
        let mut t = for_tests_table();
        t.classes = vec![
            PlayerClass { cidx: crate::borg_types::ClassIdx(0), name: b"Warrior".to_vec(), ..Default::default() },
            PlayerClass { cidx: crate::borg_types::ClassIdx(1), name: b"Mage".to_vec(), ..Default::default() },
        ];
        assert!(install(t));
        assert_eq!(find_class(b"mage"), 1);
        assert_eq!(find_class(b"WARRIOR"), 0);
        assert_eq!(find_class(b"Mag"), -1);
        assert_eq!(class_name_by_id(1), b"Mage");
    }

    #[test]
    fn the_test_table_is_the_games() {
        for_tests();
        assert_eq!(z_info().pack_size, 23);
        // the eight directions of ddx_ddd are the keypad directions of ddd
        for i in 0..8 {
            let d = ddd(i);
            assert_eq!((ddx(d), ddy(d)), (ddx_ddd(i), ddy_ddd(i)));
        }
        // a second table is refused
        assert!(!install(know().clone()));
    }

    #[test]
    fn flag_has_end_is_false_even_on_an_empty_set() {
        assert!(!flag_has(&[], FLAG_END));
        assert!(!flag_has(&[0xff], FLAG_END));
    }

    #[test]
    fn flag_has_matches_the_c_macros() {
        // FLAG_OFFSET(2) = 0, FLAG_BINARY(2) = 1 << 1
        assert!(flag_has(&[0x02], 2));
        assert!(!flag_has(&[0x02], 1));
        assert!(flag_has(&[0x01], 1));
        assert!(flag_has(&[0x80], 8));
        assert!(flag_has(&[0x00, 0x01], 9));
        assert!(flag_has(&[0x00, 0x80], 16));
        assert!(!flag_has(&[0xff, 0x7f], 16));
    }

    #[test]
    #[should_panic(expected = "out of range")]
    fn flag_has_past_an_empty_set_panics() {
        // the reviewer's reproducer: C read address 0x2
        flag_has(&[], 9);
    }

    #[test]
    #[should_panic(expected = "out of range")]
    fn flag_has_past_the_last_byte_panics() {
        // C read the byte after a one-byte allocation
        flag_has(&[0], 9);
    }

    #[test]
    #[should_panic(expected = "out of range")]
    fn flag_has_negative_panics() {
        flag_has(&[0xff; 8], -1);
    }

    #[test]
    fn flag_next_matches_the_c_loop() {
        let f = [0b0000_0101u8, 0, 0b1000_0000];
        assert_eq!(flag_next(&f, FLAG_START), 1);
        assert_eq!(flag_next(&f, 2), 3);
        assert_eq!(flag_next(&f, 4), 24);
        assert_eq!(flag_next(&f, 25), FLAG_END);
        // a start past FLAG_MAX reads nothing
        assert_eq!(flag_next(&f, 1000), FLAG_END);
        assert_eq!(flag_next(&[], FLAG_START), FLAG_END);
    }

    #[test]
    #[should_panic(expected = "before FLAG_START")]
    fn flag_next_from_flag_end_panics() {
        // C reads flags[-1]
        flag_next(&[0xff], FLAG_END);
    }

    #[test]
    #[should_panic(expected = "before FLAG_START")]
    fn flag_next_negative_panics() {
        flag_next(&[0xff], -5);
    }
}

#[cfg(test)]
mod arith_tests {
    //! `distance` and `modify_stat_value` are computed in Rust, as C does
    //! (checked against the C functions on 547,157 inputs, see
    //! docs/REVIEW-RESPONSE-821cad310.md); the inputs where C's `int`
    //! arithmetic overflows panic (second review of 821cad310, finding 2).
    use super::{distance, loc, modify_stat_value};

    #[test]
    fn values_as_c() {
        assert_eq!(distance(loc { x: 0, y: 0 }, loc { x: 3, y: 4 }), 5);
        assert_eq!(distance(loc { x: 10, y: -2 }, loc { x: -10, y: -2 }), 20);
        assert_eq!(modify_stat_value(17, 2), 28);
        assert_eq!(modify_stat_value(28, -1), 18);
        assert_eq!(modify_stat_value(20, -1), 18);
        assert_eq!(modify_stat_value(5, -3), 3);
        assert_eq!(modify_stat_value(32760, 1), 32770i32 as i16); // C's int16_t
    }

    #[test]
    #[should_panic(expected = "overflows int")]
    fn distance_min_int() {
        distance(loc { x: i32::MIN, y: 0 }, loc { x: 1, y: 0 });
    }

    #[test]
    #[should_panic(expected = "overflows int")]
    fn stat_max_int() {
        modify_stat_value(i32::MAX, 1);
    }

    #[test]
    #[should_panic(expected = "overflows int")]
    fn stat_min_amount() {
        modify_stat_value(18, i32::MIN);
    }
}
