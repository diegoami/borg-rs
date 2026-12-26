//! The live game values the Borg reads (Track O, O7): what the donor's
//! decision code read from the engine at the moment it decided, read here
//! at the engine boundary instead and kept in the state (`st.game`).
//!
//! The game changes these values only while it runs, never while a Borg
//! entry runs, except where the Borg lends its state to an engine call that
//! may run the game (`engine::lend`) or sets an option itself
//! (`engine::option_set`). The boundary reads them again at each of those
//! points (`engine::read_game_view`), so every read in decision code sees
//! what the donor's engine call returned at that moment. A test builds its
//! own record.

use crate::headers::z_type_h::loc;

/// The live game values (see the module).
#[derive(Clone, Debug, Default)]
pub struct GameView {
    /// `player->opts.opt[i]` for `i < OPT_MAX`
    pub opts: Vec<bool>,
    /// `player->timed[i]` for `i < TMD_MAX`
    pub timed: Vec<i16>,
    /// `player->state.pflags`
    pub pflags: [u8; 3],
    /// `turn`: the game turn
    pub turn: i32,
    /// `(cave->width, cave->height)`, `None` when there is no level
    pub cave_size: Option<(i32, i32)>,
    /// `player->race->ridx`, `player->class->cidx` (`None` while unset)
    pub race: Option<u32>,
    pub class: Option<u32>,
    /// `player->spell_flags[0..total_spells]`
    pub spell_flags: Vec<u8>,
    /// `spell_chance(i)` for `i < total_spells`, read while there is a
    /// level and a class (`None` otherwise)
    pub spell_chances: Lazy<Option<Vec<i16>>>,
    /// `player_flags(player, f)`: the race and class object flags (zero
    /// while the race or class is unset)
    pub player_flags: [u8; 5],
    /// `dice_random_value` of each effect dice with an expression: of the
    /// kinds that have one, as `(kidx, values in list order)` by kidx; and
    /// of each spell of the player's class, by spell index.
    pub kind_dice: Lazy<Vec<(usize, Vec<crate::knowledge::RandomValue>)>>,
    pub spell_dice: Lazy<Vec<Vec<crate::knowledge::RandomValue>>>,
    /// `k_info[kidx].aware`, by kidx
    pub kind_aware: Vec<bool>,
    /// `player_has_temporary_brand(player, i)` for `i < brand_max`, and
    /// `player_has_temporary_slay(player, i)` for `i < slay_max`
    pub temporary_brands: Lazy<Vec<bool>>,
    pub temporary_slays: Lazy<Vec<bool>>,
    /// `player->upkeep->arena_level` (false without upkeep)
    pub arena_level: bool,
    /// `player_is_shapechanged(player)`
    pub shapechanged: Lazy<bool>,
    /// `player->opts.delay_factor`
    pub delay_factor: u8,
    /// `player->died_from`, `player->full_name` (bytes up to the NUL)
    pub died_from: Vec<u8>,
    pub full_name: Vec<u8>,
    /// The player fields borg-trait.c reads (`None` before the player is
    /// set up)
    pub notice: Option<PlayerNotice>,
    /// `no_light(player)`, read while there is a level
    pub no_light: Lazy<Option<bool>>,
    /// The geometry of the current terminal (`Term`; `None` for NULL)
    pub term: Option<TermGeometry>,
    /// `panel_contains_hook != NULL`
    pub panel_hook: bool,
    /// The squares of the current level, read on first use (see `Squares`)
    pub squares: Squares,
    /// `player->grid`
    pub player_grid: loc,
    /// The engine's answers about live objects, read on first use (see
    /// `Objects`)
    pub objects: Objects,
}

/// The fields of a game monster (`struct monster`) the Borg cheats.
#[derive(Clone, Copy, Debug)]
pub struct MonsterView {
    pub midx: crate::borg_types::MonIdx,
    pub grid: loc,
    pub hp: i16,
    pub maxhp: i16,
    pub m_timed: [i16; crate::headers::list_mon_timed_h::MON_TMD_MAX as usize],
    pub mspeed: u8,
    pub slow_level: i32,
    /// `race->ridx`, `None` for a NULL race (an unused slot).
    pub ridx: Option<crate::borg_types::RaceIdx>,
    /// `attr`: the colour the monster is drawn in
    pub attr: u8,
    /// `mimicked_obj != NULL`: the monster mimics an object
    pub mimics: bool,
}

/// Where a live object is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ObjectAt {
    /// `player->upkeep->inven[slot]`, `player->body.slots[slot].obj`,
    /// `player->upkeep->quiver[slot]` (an object with a kind)
    Pack(usize),
    Equip(usize),
    Quiver(usize),
    /// entry `slot` of `store_stock_list(&stores[shop], ...)`
    Ware(usize, usize),
}

/// A question about a live object, answered by the engine's own function.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ObjectQuery {
    /// `inven_carry_num(player, obj)`, `inven_quiver_stack_room(player,
    /// obj)`, `inven_merge_num(player, obj)` (wares only)
    CarryCapacity,
    QuiverStackRoom,
    MergeCapacity,
    /// the native sale quote of `quantity` copies to `shop`
    SaleQuote { shop: crate::borg_types::ShopIdx, quantity: i32 },
    /// the store's public price of one copy, `price_item(store, obj,
    /// false, 1)` (wares only; the ware's own shop)
    PurchaseQuote,
    /// Whether a shop would refuse the object as worthless.
    WorthlessSale,
    /// the object's learning key (carried objects only)
    LearningKey,
}

/// The engine's answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ObjectAnswer {
    Number(i32),
    Key(Vec<u8>),
}

impl ObjectAnswer {
    /// The number (panics for a key).
    pub fn number(&self) -> i32 {
        match self {
            ObjectAnswer::Number(n) => *n,
            ObjectAnswer::Key(_) => panic!("borg-rs: a number was asked of a key"),
        }
    }
}

/// The engine's answers about live objects as they are when the record is
/// read: like `Squares`, an answer is read on its first use (by the reader
/// the engine boundary supplies; `None` where there is no object) and kept
/// until the record is read again, at every point where the game may have
/// run. A test holds the answers it needs and has no reader.
#[derive(Clone, Debug, Default)]
pub struct Objects {
    read: Option<fn(ObjectAt, ObjectQuery) -> Option<ObjectAnswer>>,
    cells: std::cell::RefCell<std::collections::HashMap<(ObjectAt, ObjectQuery), Option<ObjectAnswer>>>,
}

impl Objects {
    /// Answers read by `read` on first use.
    pub fn new(read: Option<fn(ObjectAt, ObjectQuery) -> Option<ObjectAnswer>>) -> Objects {
        Objects { read, cells: Default::default() }
    }

    /// Answers already known (for tests).
    #[cfg(test)]
    pub fn known(cells: impl IntoIterator<Item = ((ObjectAt, ObjectQuery), Option<ObjectAnswer>)>) -> Objects {
        Objects { read: None, cells: std::cell::RefCell::new(cells.into_iter().collect()) }
    }

    /// The answer to `query` about the object at `at` (`None` for no object).
    pub fn get(&self, at: ObjectAt, query: ObjectQuery) -> Option<ObjectAnswer> {
        if let Some(a) = self.cells.borrow().get(&(at, query)) {
            return a.clone();
        }
        let read = self.read.expect("borg-rs: no game to ask about an object");
        let a = read(at, query);
        self.cells.borrow_mut().insert((at, query), a.clone());
        a
    }
}

/// What the Borg reads of one grid of the current level.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Square {
    /// The grid's flags (`None` out of bounds, where the engine's accessors
    /// would read outside the level)
    pub flags: Option<SquareFlags>,
    /// The top floor object as `borg_get_top_object` finds it (`None` for
    /// no such object, or out of bounds)
    pub floor: Option<FloorTop>,
}

/// The flags of an in-bounds grid.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SquareFlags {
    /// `square_isvault`, `square_isno_teleport`, `square_isglow`,
    /// `square_islit`
    pub vault: bool,
    pub no_teleport: bool,
    pub glow: bool,
    pub lit: bool,
    /// `square(cave, grid)->feat`
    pub feat: u8,
    /// `square_shopnum(cave, grid)`
    pub shopnum: i32,
}

/// The fields of the top floor object the Borg reads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FloorTop {
    /// `obj->pval`, `obj->known != NULL`
    pub pval: i16,
    pub has_known: bool,
}

/// The squares of the current level as they are when the record is read.
/// A square is read on its first use (by the reader the engine boundary
/// supplies) and kept until the record is read again, which happens at
/// every point where the game may have run; so a square reads what the
/// engine would have given at the moment of the use. A test fills the
/// squares it needs and has no reader.
#[derive(Clone, Debug, Default)]
pub struct Squares {
    read: Option<fn(i32, i32) -> Square>,
    cells: std::cell::RefCell<std::collections::HashMap<(i32, i32), Square>>,
}

impl Squares {
    /// Squares read by `read` on first use.
    pub fn new(read: Option<fn(i32, i32) -> Square>) -> Squares {
        Squares { read, cells: Default::default() }
    }

    /// Squares already known (for tests).
    #[cfg(test)]
    pub fn known(cells: impl IntoIterator<Item = ((i32, i32), Square)>) -> Squares {
        Squares { read: None, cells: std::cell::RefCell::new(cells.into_iter().collect()) }
    }

    /// The square at `(x, y)`.
    pub fn get(&self, at: loc) -> Square {
        let (x, y) = (at.x, at.y);
        if let Some(s) = self.cells.borrow().get(&(x, y)) {
            return *s;
        }
        let read = self.read.expect("borg-rs: no current level to read a square of");
        let s = read(x, y);
        self.cells.borrow_mut().insert((x, y), s);
        s
    }
}


/// Panel geometry of the current terminal (`Term`), as read by
/// `borg_panel_hgt(&st.game)` / `borg_panel_wid(&st.game)`.
#[derive(Clone, Copy, Debug)]
pub struct TermGeometry {
    /// `Term == angband_term[0]`
    pub is_main: bool,
    pub wid: i32,
    pub hgt: i32,
    pub offset_x: i32,
    pub offset_y: i32,
    pub row_top_map: i32,
    pub row_bottom_map: i32,
    pub col_map: i32,
    pub tile_width: i32,
    pub tile_height: i32,
}

/// The player fields that borg-trait.c reads (`borg_notice_player`,
/// `borg_notice_equipment`), copied.
#[derive(Clone, Copy, Debug)]
pub struct PlayerNotice {
    pub lev: i16,
    pub max_lev: i16,
    pub total_winner: u16,
    pub exp: i32,
    pub max_exp: i32,
    pub depth: i16,
    pub max_depth: i16,
    pub au: i32,
    pub word_recall: i16,
    pub chp: i16,
    pub mhp: i16,
    pub csp: i16,
    pub msp: i16,
    pub stat_cur: [i16; 5],
    pub stat_max: [i16; 5],
    /// `player->player_hp` (hit points per level)
    pub player_hp: [i16; 50],
    /// `player->upkeep->new_spells`
    pub new_spells: i32,
    /// `player->obj_k->modifiers` (the modifier runes the player knows)
    pub obj_k_modifiers: [i16; 16],
}


/// A value of the view that is read on its first use, not with the rest
/// of the view: the values the donor read only where a decision used them
/// (spell chances, dice, temporary effects, the light at the player's
/// grid), so an entry that uses none of them makes none of their reads.
#[derive(Clone, Debug)]
pub struct Lazy<T> {
    value: std::cell::OnceCell<T>,
    read: Option<fn() -> T>,
}

impl<T: Default> Default for Lazy<T> {
    fn default() -> Self {
        Lazy { value: std::cell::OnceCell::new(), read: None }
    }
}

impl<T: Default> Lazy<T> {
    /// A value `read` reads on its first use.
    pub fn reading(read: fn() -> T) -> Lazy<T> {
        Lazy { value: std::cell::OnceCell::new(), read: Some(read) }
    }

    /// A value already known (for tests).
    #[cfg(test)]
    pub fn known(value: T) -> Lazy<T> {
        Lazy { value: std::cell::OnceCell::from(value), read: None }
    }

    /// The value, read now if it was not yet (the default without a
    /// reader).
    pub fn value(&self) -> &T {
        self.value.get_or_init(|| self.read.map_or_else(T::default, |read| read()))
    }
}

/// The game view as the Borg holds it (`st.game`): read on its first use
/// after each point where the game may have run (`engine::enter`,
/// `engine::lend`, `engine::option_set`). Every entry reads the player's
/// basic fields (`borg_notice_player`, before the queued-key return); the
/// costlier parts (spell chances, dice, temporary brands and slays, the
/// shape, `no_light`) are each read on their own first use, so an entry that
/// only returns the second key of a queued command does not read them, as
/// the donor did not read them there. Reads have no effect
/// (Track O, rule 1), so reading on first use gives every value the donor's
/// read gave. A test sets a view it built (`LiveGame::known`).
#[derive(Debug, Default)]
pub struct LiveGame {
    view: std::cell::OnceCell<GameView>,
    read: Option<fn() -> GameView>,
}

impl LiveGame {
    /// A view `read` reads on its first use.
    pub fn reading(read: fn() -> GameView) -> LiveGame {
        LiveGame { view: std::cell::OnceCell::new(), read: Some(read) }
    }

    /// A view already read (for tests).
    #[cfg(test)]
    pub fn known(view: GameView) -> LiveGame {
        LiveGame { view: std::cell::OnceCell::from(view), read: None }
    }
}

impl std::ops::Deref for LiveGame {
    type Target = GameView;
    fn deref(&self) -> &GameView {
        self.view.get_or_init(|| self.read.map_or_else(GameView::default, |read| read()))
    }
}

impl std::ops::DerefMut for LiveGame {
    fn deref_mut(&mut self) -> &mut GameView {
        let _ = std::ops::Deref::deref(self);
        self.view.get_mut().expect("the view was just read")
    }
}

impl GameView {
    /// The flags of the grid at `(x, y)` (panics out of bounds).
    pub fn square(&self, at: loc) -> SquareFlags {
        let (x, y) = (at.x, at.y);
        self.squares.get(loc { x: x, y: y }).flags.expect("grid out of bounds")
    }

    /// `borg_get_top_object(cave, loc(x, y))`: the top floor object that is
    /// not ignored, if any.
    pub fn top_floor_object(&self, at: loc) -> Option<FloorTop> {
        let (x, y) = (at.x, at.y);
        self.squares.get(loc { x: x, y: y }).floor
    }

    /// The geometry of the current terminal.
    pub fn term(&self) -> TermGeometry {
        self.term.expect("borg-rs: no current terminal")
    }

    /// `panel_contains(y, x)` (game-input.c) with the text UI's hook
    /// (`textui_panel_contains`, ui-output.c): is the grid on the map panel
    /// of the current terminal? The arguments are C `unsigned int`s (a
    /// negative value wraps, as in C).
    pub fn panel_contains(&self, at: loc) -> bool {
        let (y, x) = (at.y, at.x);
        if !self.panel_hook {
            return true;
        }
        let Some(t) = self.term else { return true };
        let (hgt, wid) = if t.is_main {
            // SCREEN_HGT, SCREEN_WID (ui-term.h)
            ((t.hgt - t.row_top_map - t.row_bottom_map) / t.tile_height, (t.wid - t.col_map - 1) / t.tile_width)
        } else {
            (t.hgt / t.tile_height, t.wid / t.tile_width)
        };
        (y as u32).wrapping_sub(t.offset_y as u32) < hgt as u32 && (x as u32).wrapping_sub(t.offset_x as u32) < wid as u32
    }

    /// `k_info[kidx].aware` (panics out of range).
    pub fn kind_aware(&self, kidx: crate::borg_types::KindIdx) -> bool {
        assert!(kidx.ix() < self.kind_aware.len(), "object kind {kidx} out of range");
        self.kind_aware[kidx.ix()]
    }

    /// `player_has_temporary_brand(player, idx)`: a timed effect with this
    /// temporary brand is on (false for an index no brand has).
    pub fn has_temporary_brand(&self, brand: crate::borg_types::BrandIdx) -> bool {
        self.temporary_brands.value().get(brand.ix()).copied().unwrap_or(false)
    }

    /// `player_has_temporary_slay(player, idx)`.
    pub fn has_temporary_slay(&self, slay: crate::borg_types::SlayIdx) -> bool {
        self.temporary_slays.value().get(slay.ix()).copied().unwrap_or(false)
    }

    /// `player_is_shapechanged(player)`.
    pub fn shapechanged(&self) -> bool {
        *self.shapechanged.value()
    }

    /// The player fields borg-trait.c reads.
    pub fn notice(&self) -> PlayerNotice {
        self.notice.expect("player not set up")
    }

    /// `no_light(player)`: the player's grid is not seen.
    pub fn no_light(&self) -> bool {
        self.no_light.value().expect("borg-rs: no current level")
    }

    /// The player's race (`player->race`).
    pub fn race(&self) -> &'static crate::knowledge::PlayerRace {
        crate::knowledge::player_race(crate::borg_types::PlayerRaceIdx(self.race.expect("borg-rs: the player has no race")))
    }

    /// The player's class (`player->class`).
    pub fn class(&self) -> &'static crate::knowledge::PlayerClass {
        crate::knowledge::class(crate::borg_types::ClassIdx(self.class.expect("borg-rs: the player has no class")))
    }

    /// `player->spell_flags[sidx]` (panics out of range).
    pub fn spell_flags(&self, sidx: crate::borg_types::SpellIdx) -> u8 {
        assert!(sidx.0 >= 0 && sidx.ix() < self.spell_flags.len(), "spell index out of range");
        self.spell_flags[sidx.ix()]
    }

    /// `spell_okay_to_cast(player, index)`: the spell is learned.
    pub fn spell_okay_to_cast(&self, sidx: crate::borg_types::SpellIdx) -> bool {
        // PY_SPELL_LEARNED (player.h)
        self.spell_flags(sidx) & 0x01 != 0
    }

    /// `spell_chance(index)`: the fail rate of a spell; 100 where C finds
    /// no spell.
    pub fn spell_chance(&self, sidx: crate::borg_types::SpellIdx) -> i16 {
        let chances = self.spell_chances.value().as_ref().expect("borg-rs: spell chances read without a level");
        usize::try_from(sidx.0).ok().and_then(|i| chances.get(i)).copied().unwrap_or(100)
    }

    /// The average magnitude of each effect of a kind at `level`, as
    /// `(index, subtype, amount)` (see `knowledge::effect_values`).
    pub fn kind_effect_values(&self, kidx: crate::borg_types::KindIdx, level: i32) -> Vec<(u16, i32, i64)> {
        let kind_dice = self.kind_dice.value();
        let live = kind_dice.binary_search_by_key(&kidx, |(k, _)| crate::borg_types::KindIdx((*k) as u16)).map_or(&[][..], |i| &kind_dice[i].1[..]);
        crate::knowledge::effect_values(&crate::knowledge::kind(kidx).effect_list, live, level, |t| self.timed(t))
    }

    /// The same for the spell with this index (`spell_by_index`; panics
    /// where C gets NULL).
    pub fn spell_effect_values(&self, sidx: crate::borg_types::SpellIdx, level: i32) -> Vec<(u16, i32, i64)> {
        let spell = self.class().spell_by_index(sidx).expect("spell_by_index: no such spell");
        crate::knowledge::effect_values(&spell.effect_list, &self.spell_dice.value()[sidx.ix()], level, |t| self.timed(t))
    }

    /// `obj_kind_can_browse(&k_info[kidx])`: the player's class can
    /// browse books of this kind.
    pub fn can_browse(&self, kidx: crate::borg_types::KindIdx) -> bool {
        let k = crate::knowledge::kind(kidx);
        self.class().can_browse(k.tval, k.sval)
    }

    /// `player_opt(opt)`: `player->opts.opt[opt]`.
    pub fn opt(&self, opt: u32) -> bool {
        self.opts[opt as usize]
    }

    /// `player->timed[idx]` (panics out of range).
    pub fn timed(&self, tmd: crate::borg_types::TmdIdx) -> i16 {
        assert!(tmd.ix() < self.timed.len(), "timed index out of range");
        self.timed[tmd.ix()]
    }

    /// `player_has(player, flag)`: `pf_has(player->state.pflags, flag)`.
    pub fn has(&self, flag: u32) -> bool {
        crate::knowledge::flag_has(&self.pflags, flag as i32)
    }

    /// `(cave->width, cave->height)` of the current level.
    pub fn cave_size(&self) -> (i32, i32) {
        self.cave_size.expect("borg-rs: no current level")
    }

    /// `square_in_bounds(cave, loc(x, y))` on the current level.
    pub fn in_bounds(&self, at: loc) -> bool {
        let (x, y) = (at.x, at.y);
        let (w, h) = self.cave_size();
        square_in_bounds(w, h, loc { x, y })
    }

    /// `square_in_bounds_fully(cave, loc(x, y))` on the current level.
    pub fn in_bounds_fully(&self, at: loc) -> bool {
        let (x, y) = (at.x, at.y);
        let (w, h) = self.cave_size();
        square_in_bounds_fully(w, h, loc { x, y })
    }
}

/// `square_in_bounds(c, grid)` (cave-square.c) for a level of this size.
pub fn square_in_bounds(width: i32, height: i32, grid: loc) -> bool {
    grid.x >= 0 && grid.x < width && grid.y >= 0 && grid.y < height
}

/// `square_in_bounds_fully(c, grid)` (cave-square.c) for a level of this
/// size.
pub fn square_in_bounds_fully(width: i32, height: i32, grid: loc) -> bool {
    grid.x > 0 && grid.x < width - 1 && grid.y > 0 && grid.y < height - 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn squares_are_read_once_per_record() {
        use std::sync::atomic::{AtomicU32, Ordering};
        static READS: AtomicU32 = AtomicU32::new(0);
        fn read(x: i32, _y: i32) -> Square {
            READS.fetch_add(1, Ordering::Relaxed);
            Square { flags: Some(SquareFlags { feat: x as u8, ..Default::default() }), floor: None }
        }
        let g = GameView { squares: Squares::new(Some(read)), ..Default::default() };
        assert_eq!(g.square(loc { x: 3, y: 1 }).feat, 3);
        assert_eq!(g.square(loc { x: 3, y: 1 }).feat, 3);
        assert_eq!(g.square(loc { x: 4, y: 1 }).feat, 4);
        assert_eq!(READS.load(Ordering::Relaxed), 2);
        // a test record holds its squares without a reader
        let lit = Square { flags: Some(SquareFlags { lit: true, ..Default::default() }), floor: Some(FloorTop { pval: 2, has_known: true }) };
        let g = GameView { squares: Squares::known([((1, 2), lit)]), ..Default::default() };
        assert!(g.square(loc { x: 1, y: 2 }).lit);
        assert_eq!(g.top_floor_object(loc { x: 1, y: 2 }).map(|o| o.pval), Some(2));
    }

    #[test]
    fn object_answers_are_kept_per_record() {
        let quote = ObjectQuery::SaleQuote { shop: crate::borg_types::ShopIdx(2), quantity: 1 };
        let g = GameView {
            objects: Objects::known([
                ((ObjectAt::Ware(7, 0), ObjectQuery::MergeCapacity), Some(ObjectAnswer::Number(3))),
                ((ObjectAt::Pack(1), quote), None),
            ]),
            ..Default::default()
        };
        assert_eq!(g.objects.get(ObjectAt::Ware(7, 0), ObjectQuery::MergeCapacity).map(|a| a.number()), Some(3));
        // no object in the slot
        assert_eq!(g.objects.get(ObjectAt::Pack(1), quote), None);
    }

    #[test]
    fn panel_contains_follows_textui() {
        let term = TermGeometry {
            is_main: true, wid: 80, hgt: 24, offset_x: 33, offset_y: 11,
            row_top_map: 1, row_bottom_map: 1, col_map: 13, tile_width: 1, tile_height: 1,
        };
        let mut g = GameView { term: Some(term), panel_hook: true, ..Default::default() };
        // SCREEN_HGT = 24 - 1 - 1 = 22, SCREEN_WID = 80 - 13 - 1 = 66
        assert!(g.panel_contains(loc { y: 11, x: 33 }));
        assert!(g.panel_contains(loc { y: 32, x: 98 }));
        assert!(!g.panel_contains(loc { y: 33, x: 98 }));
        assert!(!g.panel_contains(loc { y: 32, x: 99 }));
        // below the offset: unsigned arithmetic wraps
        assert!(!g.panel_contains(loc { y: 10, x: 40 }));
        // another terminal: its size in tiles
        g.term = Some(TermGeometry { is_main: false, tile_width: 2, ..term });
        assert!(g.panel_contains(loc { y: 11 + 23, x: 33 + 39 }));
        assert!(!g.panel_contains(loc { y: 11 + 24, x: 33 }));
        assert!(!g.panel_contains(loc { y: 11, x: 33 + 40 }));
        // no hook, or no Term: always on the panel
        g.panel_hook = false;
        assert!(g.panel_contains(loc { y: 0, x: 0 }));
        g.panel_hook = true;
        g.term = None;
        assert!(g.panel_contains(loc { y: 0, x: 0 }));
    }

    #[test]
    fn bounds_as_cave_square_c() {
        // a 198 x 66 level
        assert!(square_in_bounds(198, 66, loc { x: 0, y: 0 }));
        assert!(!square_in_bounds_fully(198, 66, loc { x: 0, y: 5 }));
        assert!(square_in_bounds_fully(198, 66, loc { x: 1, y: 1 }));
        assert!(square_in_bounds_fully(198, 66, loc { x: 196, y: 64 }));
        assert!(!square_in_bounds_fully(198, 66, loc { x: 197, y: 64 }));
        assert!(square_in_bounds(198, 66, loc { x: 197, y: 65 }));
        assert!(!square_in_bounds(198, 66, loc { x: 198, y: 65 }));
        assert!(!square_in_bounds(198, 66, loc { x: -1, y: 0 }));
    }
}
