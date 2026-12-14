//! Track O2, O13: the Borg's own vocabulary for the numbers it hands the
//! game.
//!
//! The donor names an item, a direction or a menu entry by a bare integer;
//! a slot of the item list and a direction are both `int`, and nothing
//! stops one from being passed as the other. These types name what the
//! number is. They are plain wrappers with the donor's value inside (the
//! field is public), so a decision computes exactly what the donor
//! computed and a [`Command`](crate::borg_execute::Command) carries it.
//!
//! Grid positions are the engine's `loc` (a struct, not a bare integer);
//! counts (turns to rest, a quantity) stay integers.

/// A slot of the Borg's item list: the pack (below `inven_wield`), the
/// equipment (from `inven_wield` to `quiver_start`) and the quiver (from
/// `quiver_start`). The executor turns it into the letter or digit the
/// game's prompt expects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Slot(pub i32);

impl Slot {
    /// The index into the item list.
    pub fn ix(self) -> usize {
        self.0 as usize
    }
}

/// A direction as on the keypad: 1 to 9 (5 is the Borg's own grid), as the
/// donor's `I2D` queues it (`'0' + dir`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Dir(pub i32);

impl Dir {
    /// The key of the direction (`I2D`: `'0' + dir`).
    pub fn key(self) -> crate::headers::ui_event_h::keycode_t {
        (self.0 + i32::from(b'0')) as crate::headers::ui_event_h::keycode_t
    }

    /// The column offset of one step (`ddx[dir]`).
    pub fn dx(self) -> i32 {
        i32::from(crate::knowledge::ddx(self))
    }

    /// The row offset of one step (`ddy[dir]`).
    pub fn dy(self) -> i32 {
        i32::from(crate::knowledge::ddy(self))
    }
}

/// An entry of a lettered menu by its index: a spell in a book, a race or
/// a class at birth (the letter is `all_letters_nohjkl[index]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MenuEntry(pub i32);

/// An effect of a multi-effect device by its index (the key is
/// `'b' + index`, as the donor queued it).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EffectChoice(pub i32);

/// A weapon brand by the Borg's own brand index (`BORG_BRAND_*`, carry 0153):
/// the weak (x2) or the strong (x3) brand of an element (#487). Index 0
/// (`BORG_BRAND_NONE`, also `BrandIdx::default()`) is the table's blank
/// entry; `brand_index` says "no brand" with `None`, not with index 0, so
/// the type has no `NONE` of its own (`BORG_BRAND_NONE` is index 0). The
/// `BORG_BRAND_*` constants are of this type, and an item's brands are read
/// and written only through `BorgItem::brand` and `BorgItem::set_brand`
/// (#492). The vanilla build stores the game's brand index in this array, as
/// the stock Borg did; its readers and writers say so where they wrap it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BrandIdx(pub usize);

impl BrandIdx {
    /// The index into an item's brands (`item.brands`).
    pub fn ix(self) -> usize {
        self.0
    }
}

/// A slay by the game's index (`slays[idx]`, `player_has_temporary_slay`).
/// Index 0 is the table's blank entry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SlayIdx(pub usize);

impl SlayIdx {
    /// The index into the game's slay table or a temporary-slay array.
    pub fn ix(self) -> usize {
        self.0
    }
}

/// A timed effect by the game's index (`TMD_*`, `player->timed[idx]`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TmdIdx(pub u32);

impl TmdIdx {
    /// The index into `player->timed`.
    pub fn ix(self) -> usize {
        self.0 as usize
    }
}

/// A monster race by its index in the game's race table (`r_info[ridx]`,
/// `race->ridx`). 0 is the table's unused first entry, which the kill
/// records use for "no race".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RaceIdx(pub u16);

impl RaceIdx {
    /// The index into the race table.
    pub fn ix(self) -> usize {
        usize::from(self.0)
    }
}

/// An object kind by its index in the game's kind table (`k_info[kidx]`,
/// `kind->kidx`). 0 is the table's unused first entry, which the take
/// records use for "no object".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KindIdx(pub u16);

impl KindIdx {
    /// The index into the kind table.
    pub fn ix(self) -> usize {
        usize::from(self.0)
    }
}

impl core::fmt::Display for RaceIdx {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.fmt(f)
    }
}

impl core::fmt::Display for KindIdx {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.fmt(f)
    }
}

/// A monster by the game's index (`mon->midx`, `cave_monster(cave, midx)`).
/// 0 is no monster, as in the game's list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MonIdx(pub i32);

/// A kill record by its index in the Borg's kill list (`borg_kills[i]`).
/// 0 is the list's unused first record.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KillIdx(pub u16);

impl KillIdx {
    /// The index into the kill list.
    pub fn ix(self) -> usize {
        usize::from(self.0)
    }
}

/// A slot the town planner names in a list other than the Borg's own item
/// list's equipment: a ware of a shop's stock, a stack of the Home's stock,
/// or a pack stack, as the record's shop or place says. The planner's
/// records keep it as the game's `u8`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StockSlot(pub u8);

impl StockSlot {
    /// The index into the list the record names.
    pub fn ix(self) -> usize {
        usize::from(self.0)
    }
}

impl core::fmt::Display for StockSlot {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.fmt(f)
    }
}

impl From<StockSlot> for usize {
    fn from(s: StockSlot) -> usize {
        s.ix()
    }
}

impl From<StockSlot> for i64 {
    fn from(s: StockSlot) -> i64 {
        i64::from(s.0)
    }
}

/// An artifact by the game's index (`obj->artifact->aidx`), 0 for none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ArtIdx(pub u8);

impl ArtIdx {
    /// No artifact (the game's 0).
    pub const NONE: ArtIdx = ArtIdx(0);
}

impl core::fmt::Display for ArtIdx {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.fmt(f)
    }
}

/// An ego item type by the game's index (`obj->ego->eidx`), 0 for none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EgoIdx(pub u8);

impl EgoIdx {
    /// No ego type (the game's 0).
    pub const NONE: EgoIdx = EgoIdx(0);

    /// The index into the ego table.
    pub fn ix(self) -> usize {
        usize::from(self.0)
    }
}

impl core::fmt::Display for EgoIdx {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.fmt(f)
    }
}

/// An activation by the game's index (`activation.index`, `obj->activation`),
/// 0 for none or for a name the Borg could not find (#483).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ActIdx(pub i32);

impl ActIdx {
    /// No activation (the game's 0).
    pub const NONE: ActIdx = ActIdx(0);

    /// The index into the Borg's activation counts (`borg.activation`), as
    /// the donor's `as usize`.
    pub fn ix(self) -> usize {
        self.0 as usize
    }
}

impl core::fmt::Display for ActIdx {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.fmt(f)
    }
}

/// An effect by the game's index (`effect_index`, `EF_*`), as a class's spell
/// table gives a spell's first effect (#483).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EffectIdx(pub u16);

impl From<EffectIdx> for u32 {
    fn from(e: EffectIdx) -> u32 {
        u32::from(e.0)
    }
}

/// A shop by the game's store index (`f_info[feat].shopnum - 1`, the Home
/// `BORG_HOME`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ShopIdx(pub u8);

impl ShopIdx {
    /// The Home (`BORG_HOME`).
    pub const HOME: ShopIdx = ShopIdx(crate::borg_store::BORG_HOME as u8);

    /// The index into the Borg's shop records.
    pub fn ix(self) -> usize {
        usize::from(self.0)
    }
}

impl core::fmt::Display for ShopIdx {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.fmt(f)
    }
}

impl From<ShopIdx> for usize {
    fn from(s: ShopIdx) -> usize {
        s.ix()
    }
}

impl From<ShopIdx> for i64 {
    fn from(s: ShopIdx) -> i64 {
        i64::from(s.0)
    }
}

/// An equipment position counted from `inven_wield` (0 the weapon, 1 the
/// bow, ...), as the town planner's try-on records keep it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EquipSlot(pub u8);

impl From<EquipSlot> for i64 {
    fn from(s: EquipSlot) -> i64 {
        i64::from(s.0)
    }
}

/// A spell book by its place in the class's book list (`class->magic.books`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BookIdx(pub i32);

impl BookIdx {
    /// The index into the class's book list.
    pub fn ix(self) -> usize {
        self.0 as usize
    }
}

impl core::fmt::Display for BookIdx {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.fmt(f)
    }
}

/// An up staircase by its place in the Borg's list of them
/// (`track_less`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct StairIdx(pub u16);

impl StairIdx {
    /// The index into the stair list.
    pub fn ix(self) -> usize {
        usize::from(self.0)
    }
}

/// A player race by the game's index (`player->race->ridx`), a different
/// table from the monster races of [`RaceIdx`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlayerRaceIdx(pub u32);

impl PlayerRaceIdx {
    /// The index into the game's player races.
    pub fn ix(self) -> usize {
        self.0 as usize
    }
}

impl core::fmt::Display for PlayerRaceIdx {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.fmt(f)
    }
}

/// A player class by the game's index (`player_class.cidx`, the `classes`
/// list) (#488 review).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClassIdx(pub u32);

impl ClassIdx {
    /// The index into the `classes` list, as the donor's `as usize`.
    pub fn ix(self) -> usize {
        self.0 as usize
    }
}

impl core::fmt::Display for ClassIdx {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.fmt(f)
    }
}

/// A class spell by the game's index (`class_spell.sidx`): the index into
/// `player->spell_flags` and the Borg's magic table (#488 review).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpellIdx(pub i32);

impl SpellIdx {
    /// The index into `spell_flags` or the magic table, as the donor's `as usize`.
    pub fn ix(self) -> usize {
        self.0 as usize
    }
}

impl core::fmt::Display for SpellIdx {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.fmt(f)
    }
}

/// A Borg trait (`BI_*`): the index into the Borg's trait values
/// (`borg.trait`) (#510).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TraitIdx(pub u32);

impl TraitIdx {
    /// The index into `borg.trait`.
    pub fn ix(self) -> usize {
        self.0 as usize
    }
}

/// A Borg setting by its position in the settings table (`borg_settings`,
/// the values in `borg_cfg`) (#510).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ConfigIdx(pub u16);

impl ConfigIdx {
    /// The index into `borg_cfg`.
    pub fn ix(self) -> usize {
        usize::from(self.0)
    }
}

/// A monster spell by the game's index (`monster_spell.index`, the `RSF_*`
/// flag) (#510).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MonSpellIdx(pub u16);
