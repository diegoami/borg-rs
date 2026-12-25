//! Track O: the Borg's commands and the one executor that queues their keys.
//!
//! Decision code says what the Borg does with a [`Command`] in the Borg's
//! own terms (quaff, read, zap, aim, wear, walk, cast, buy, ...) and hands
//! it to [`borg_execute`]. Only the executor (and `borg_io.rs`, which owns
//! the key queue) queues keys. Each command queues exactly the keys the
//! donor queued at the call site it replaced, in the same order, through
//! `borg_keypress`, so a zero key still notes `BAD KEY` and an overflow
//! still calls `borg_oops`.
//!
//! An item is named by its slot in the Borg's item list; the executor turns
//! it into the letter the game's prompt expects (pack letter, equipment
//! letter or quiver digit).

use crate::borg_io::{borg_keypress, KC_ENTER, ESCAPE};
use crate::borg_item::{inven_wield, quiver_start};
use crate::borg_types::{Dir, EffectChoice, MenuEntry, Slot};
use crate::engine;
use crate::headers::z_type_h::loc;
use crate::headers::ui_event_h::keycode_t;
use crate::state::BorgState;

/// One thing the Borg tells the game, in the Borg's terms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Cancel a prompt, a menu or a pending command.
    Escape,
    /// Clear a message with a space (`' '`): the "Cancelled" message after a
    /// repeated command is stopped (patched carry 0152).
    ClearMessage,
    /// Quaff the potion in this pack slot.
    Quaff(Slot),
    /// Read the scroll in this pack slot.
    Read(Slot),
    /// Eat the food in this pack slot.
    Eat(Slot),
    /// Zap the rod in this pack slot.
    Zap(Slot),
    /// Use the staff in this pack slot.
    Use(Slot),
    /// Aim the wand in this pack slot.
    Aim(Slot),
    /// Try an unknown rod or wand in an attack (`borg_attack_aux_*_bolt_unknown`):
    /// the C Borg sends the bare key there, even where carry 0152 gives the
    /// other device commands a repeat count, so these keep the bare keys.
    ZapUnknown(Slot),
    AimUnknown(Slot),
    /// Activate the equipment in this item slot (an equipment slot).
    Activate(Slot),
    /// Wear or wield the item in this item slot (pack letter).
    Wear(Slot),
    /// Wear the backup swap in this pack slot. C reads the byte before the
    /// letter array for slot -1 (an armour swap with no weapon swap,
    /// docs/c-bugs.md): that byte is padding, so the key is 0 and
    /// `borg_keypress` notes `BAD KEY`.
    WearBackup(Slot),
    /// Take off the equipment in this item slot.
    TakeOff(Slot),
    /// Start dropping an item (in the home: put it there); the item follows.
    Drop,
    /// Choose the ware with this store menu letter.
    ChooseWare(u8),
    /// Start selling an item to the store (in the home: leave it there);
    /// the item follows.
    Sell,
    /// Purchase the chosen ware (`p`).
    Purchase,
    /// Rest for this many player turns (`R`, the count, Enter).
    RestTurns(i32),
    /// Ignore the first floor item under the Borg (`k-aa`).
    IgnoreFloor,
    /// Answer a quantity prompt with this number, then Enter.
    Quantity(i32),
    /// Answer a quantity prompt with the whole stack (`*`, Enter).
    QuantityAll,
    /// Answer an item prompt with this item slot: a pack letter, or `/` and
    /// an equipment letter, or `|` and a quiver digit.
    ChooseItem(Slot),
    /// Cast the spell at this offset of the book at this pack slot (`m`).
    Cast { book: Slot, spell: MenuEntry },
    /// Start studying from the book at this pack slot (`G`).
    Study(Slot),
    /// Choose the entry with this index of a lettered menu (a spell in a
    /// book, a race or a class at birth).
    ChooseMenu(MenuEntry),
    /// Answer a direction prompt by entering targeting (`*`) and picking
    /// the first target with this key (`t` or `5`); the donor's comments
    /// call it targeting self.
    TargetPick(u8),
    /// Answer a monster prompt with this monster symbol (as the key the
    /// donor computed from it).
    MonsterSymbol(keycode_t),
    /// Shift the map panel in this direction (`L`, direction).
    LocatePanel(Dir),
    /// Refuel the light from this pack slot (`F`).
    Refuel(Slot),
    /// Answer a direction prompt with this direction (`'0' + dir`).
    Direction(Dir),
    /// Target a location (`borg_target`): target mode (`*`), location
    /// targeting (`p`), the cursor moves from `from` to `to` (diagonals
    /// first, then straight), `m` when a monster is required, and `5` to
    /// select it.
    Target { from: loc, to: loc, require_monster: bool },
    /// Alter (attack, tunnel, open) the grid in this direction (`+`).
    Alter(Dir),
    /// Fire the missile in this quiver slot (an item slot) (`f`, digit).
    Fire(Slot),
    /// Throw the item in this pack slot (`v`, letter).
    Throw(Slot),
    /// Answer a direction prompt with the current target (`5`).
    UseTarget,
    /// Hold still for a turn (`,`).
    Hold,
    /// Choose an effect of a multi-effect device (`'b' + selection`).
    ChooseEffect(EffectChoice),
    /// Move one step in this direction (the bare direction key).
    Move(Dir),
    /// Walk one step in this direction without altering (`;`, direction).
    Walk(Dir),
    /// Tunnel in this direction (`T`, direction).
    Tunnel(Dir),
    /// Start altering; the direction is queued separately (`+`).
    AlterStart,
    /// Start opening; the direction is queued separately (`o`).
    Open,
    /// Start closing; the direction is queued separately (`c`).
    Close,
    /// Start disarming; the direction is queued separately (`D`).
    Disarm,
    /// Stay in place for a turn, which enters a shop the Borg stands on
    /// (`5` as a movement key).
    StayInPlace,
    /// Take the up staircase (`<`).
    GoUp,
    /// Take the down staircase (`>`).
    GoDown,
    /// Rest in this mode (`R`, the mode key, Enter): `&` as needed, `*`
    /// for hit points and mana.
    RestMode(u8),
    /// Save the game (`^S`, as the keys `^` and `S`).
    SaveGame,
    /// Leave a changed shape: the throw command checks the form (`v`), and
    /// `r` answers its prompt.
    RevertShape,
    /// Kill the character (`Q`, `y`, `@`).
    Suicide,
    /// Start a new character at the death screen (`n`, `y`).
    NewCharacter,
    /// Ask the birth menu for a random name (`*`, Enter).
    RandomName,
    /// Accept the highlighted choice or end a text prompt (Enter).
    Accept,
    /// Answer a yes/no prompt with yes.
    Yes,
    /// Answer a yes/no prompt with no.
    No,
    /// Start inscribing an item; the item and the text follow.
    Inscribe,
    /// The text of an inscription.
    Inscription(Vec<u8>),
    /// Start removing an inscription; the item follows.
    Uninscribe,
    /// Answer an item prompt with this pack slot.
    ChoosePack(Slot),
    /// Answer an item prompt with this equipment slot (an item slot), first
    /// switching the prompt to the equipment (`/`) when `switch`.
    ChooseEquip { slot: Slot, switch: bool },
    /// Answer an item prompt with this quiver slot (an item slot), first
    /// switching the prompt to the quiver (`|`) when `switch`.
    ChooseQuiver { slot: Slot, switch: bool },
}

/// `all_letters_nohjkl[i]` as a key (a C `char`, sign-extended).
fn letter(i: i32) -> keycode_t {
    engine::all_letters_nohjkl(i) as i8 as keycode_t
}

fn key(c: u8) -> keycode_t {
    keycode_t::from(c)
}

/// A direction key (`I2D`).
fn direction(dir: Dir) -> keycode_t {
    dir.key()
}

/// The quiver digit of an item slot, as the donor computed it.
fn quiver_digit(Slot(slot): Slot) -> keycode_t {
    (i32::from(b'0') + (slot - quiver_start())) as keycode_t
}

/// The keys of `borg_target`, in the donor's order.
fn target_keys(from: loc, to: loc, require_monster: bool) -> Vec<keycode_t> {
    let mut keys = vec![key(b'*'), key(b'p')];
    let (mut x1, mut y1, x2, y2) = (from.x, from.y, to.x, to.y);

    /* Move to the location (diagonals) */
    while y1 < y2 && x1 < x2 {
        keys.push(key(b'3'));
        y1 += 1;
        x1 += 1;
    }
    while y1 < y2 && x1 > x2 {
        keys.push(key(b'1'));
        y1 += 1;
        x1 -= 1;
    }
    while y1 > y2 && x1 < x2 {
        keys.push(key(b'9'));
        y1 -= 1;
        x1 += 1;
    }
    while y1 > y2 && x1 > x2 {
        keys.push(key(b'7'));
        y1 -= 1;
        x1 -= 1;
    }

    /* Move to the location */
    while y1 < y2 {
        keys.push(key(b'2'));
        y1 += 1;
    }
    while y1 > y2 {
        keys.push(key(b'8'));
        y1 -= 1;
    }
    while x1 < x2 {
        keys.push(key(b'6'));
        x1 += 1;
    }
    while x1 > x2 {
        keys.push(key(b'4'));
        x1 -= 1;
    }

    if require_monster {
        keys.push(key(b'm'));
    }

    /* Select the target */
    keys.push(key(b'5'));
    keys
}

/// A device command (zap, use, aim, activate): the game repeats a failed
/// one up to 99 times unless it is given a repeat count, and the Borg
/// decides one action per game turn. The patched Borg sends the count `0`,
/// `1`, Enter first (patched-borg-c carry 0152, official Angband `9e4fdff`,
/// Adam Goodman's `borg_no_repeat_action`). The vanilla build keeps the
/// stock keys, which have no count.
fn no_repeat(command: u8, item: keycode_t) -> Vec<keycode_t> {
    if cfg!(feature = "vanilla-angband") {
        vec![key(command), item]
    } else {
        vec![key(b'0'), key(b'1'), KC_ENTER, key(command), item]
    }
}

/// The keys of one command, in queue order.
pub fn command_keys(cmd: Command) -> Vec<keycode_t> {
    match cmd {
        Command::Quaff(Slot(i)) => vec![key(b'q'), letter(i)],
        Command::Read(Slot(i)) => vec![key(b'r'), letter(i)],
        Command::Eat(Slot(i)) => vec![key(b'E'), letter(i)],
        Command::Zap(Slot(i)) => no_repeat(b'z', letter(i)),
        Command::Use(Slot(i)) => no_repeat(b'u', letter(i)),
        Command::Aim(Slot(i)) => no_repeat(b'a', letter(i)),
        Command::ZapUnknown(Slot(i)) => vec![key(b'z'), letter(i)],
        Command::AimUnknown(Slot(i)) => vec![key(b'a'), letter(i)],
        Command::Activate(Slot(i)) => no_repeat(b'A', letter(i - inven_wield())),
        Command::Wear(Slot(i)) => vec![key(b'w'), letter(i)],
        Command::WearBackup(Slot(i)) => vec![key(b'w'), if i == -1 { 0 } else { letter(i) }],
        Command::TakeOff(Slot(i)) => vec![key(b't'), letter(i - inven_wield())],
        Command::ChooseItem(Slot(i)) => {
            if i < inven_wield() {
                vec![letter(i)]
            } else if i < quiver_start() {
                vec![key(b'/'), letter(i - inven_wield())]
            } else {
                vec![key(b'|'), quiver_digit(Slot(i))]
            }
        }
        Command::Cast { book: Slot(book), spell: MenuEntry(spell) } => vec![key(b'm'), letter(book), letter(spell)],
        Command::Study(Slot(book)) => vec![key(b'G'), letter(book)],
        Command::ChooseMenu(MenuEntry(i)) => vec![letter(i)],
        Command::Refuel(Slot(i)) => vec![key(b'F'), letter(i)],
        Command::Fire(slot) => vec![key(b'f'), quiver_digit(slot)],
        Command::Throw(Slot(i)) => vec![key(b'v'), letter(i)],
        Command::ChoosePack(Slot(i)) => vec![letter(i)],
        Command::ChooseEquip { slot: Slot(slot), switch } => {
            let mut keys = if switch { vec![key(b'/')] } else { vec![] };
            keys.push(letter(slot - inven_wield()));
            keys
        }
        Command::ChooseQuiver { slot, switch } => {
            let mut keys = if switch { vec![key(b'|')] } else { vec![] };
            keys.push(quiver_digit(slot));
            keys
        }
        other => literal_keys(other).expect("an item command has no literal keys"),
    }
}

/// The keys of a command that names no item, or `None`: these need no
/// engine table, so a test without the engine checks them.
fn literal_keys(cmd: Command) -> Option<Vec<keycode_t>> {
    Some(match cmd {
        Command::Escape => vec![ESCAPE],
        Command::ClearMessage => vec![key(b' ')],
        Command::Drop => vec![key(b'd')],
        Command::ChooseWare(menu) => vec![menu as i8 as keycode_t],
        Command::Purchase => vec![key(b'p')],
        Command::Sell => vec![key(b's')],
        Command::RestTurns(n) => {
            let mut keys = vec![key(b'R')];
            keys.extend(n.to_string().bytes().map(keycode_t::from));
            keys.push(KC_ENTER);
            keys
        }
        Command::IgnoreFloor => vec![key(b'k'), key(b'-'), key(b'a'), key(b'a')],
        Command::Quantity(n) => {
            let mut keys: Vec<keycode_t> = n.to_string().bytes().map(keycode_t::from).collect();
            keys.push(KC_ENTER);
            keys
        }
        Command::QuantityAll => vec![key(b'*'), KC_ENTER],
        Command::TargetPick(pick) => vec![key(b'*'), key(pick)],
        Command::MonsterSymbol(k) => vec![k],
        Command::LocatePanel(dir) => vec![key(b'L'), direction(dir)],
        Command::Direction(dir) => vec![direction(dir)],
        Command::Target { from, to, require_monster } => target_keys(from, to, require_monster),
        Command::Alter(dir) => vec![key(b'+'), direction(dir)],
        Command::UseTarget => vec![key(b'5')],
        Command::Hold => vec![key(b',')],
        Command::ChooseEffect(EffectChoice(selection)) => vec![(i32::from(b'b') + selection) as keycode_t],
        Command::Move(dir) => vec![direction(dir)],
        Command::Walk(dir) => vec![key(b';'), direction(dir)],
        Command::Tunnel(dir) => vec![key(b'T'), direction(dir)],
        Command::AlterStart => vec![key(b'+')],
        Command::Open => vec![key(b'o')],
        Command::Close => vec![key(b'c')],
        Command::Disarm => vec![key(b'D')],
        Command::StayInPlace => vec![key(b'5')],
        Command::GoUp => vec![key(b'<')],
        Command::GoDown => vec![key(b'>')],
        Command::RestMode(mode) => vec![key(b'R'), key(mode), KC_ENTER],
        Command::SaveGame => vec![key(b'^'), key(b'S')],
        Command::RevertShape => vec![key(b'v'), key(b'r')],
        Command::Suicide => vec![key(b'Q'), key(b'y'), key(b'@')],
        Command::NewCharacter => vec![key(b'n'), key(b'y')],
        Command::RandomName => vec![key(b'*'), KC_ENTER],
        Command::Accept => vec![KC_ENTER],
        Command::Yes => vec![key(b'y')],
        Command::No => vec![key(b'n')],
        Command::Inscribe => vec![key(b'{')],
        // As the donor's borg_keypresses: each byte as a C `char`, sign-extended.
        Command::Inscription(text) => text.iter().map(|&c| c as i8 as i32 as keycode_t).collect(),
        Command::Uninscribe => vec![key(b'}')],
        _ => return None,
    })
}

/// Queue the keys of one command (the executor).
pub fn borg_execute(cmds: &crate::borg_execute::CommandLog, cmd: Command) {
    cmds.0.borrow_mut().push_back(Entry::Keys(cmd));
}

/// What the Borg notes about an action it took (Track O2, O13b): the donor
/// wrote these into the Borg's records at the call site, right after it
/// queued the action's keys. Deciding code hands them to the executor with
/// [`borg_record`], in order with the commands; [`apply_commands`] writes
/// them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Record {
    /// A spell was cast: its count of attempts rises
    /// (`borg_magics[spell].times++`).
    SpellCast(usize),
    /// No resting to recoup mana for a while after a preparation
    /// (`borg.no_rest_prep = turns`).
    NoRestPrep(i32),
    /// The Borg can see invisible monsters for a while after a detection
    /// (`borg.see_inv = turns`).
    SeeInv(i16),
    /// The stock Borg forgets its last multiplier kill when it judges a
    /// rest (`borg.time.last_kill_mult = 0`, 0079; vanilla build only,
    /// #502).
    ForgetMultiplierKill,
    /// The goal after an action (Track O3, O18): the donor changed the goal
    /// right after it queued the action's keys (`borg_goal_*`), for
    /// example clearing the shop goals after using an item, or forgetting
    /// the flow after a retreat step.
    Goal(crate::borg_goal::GoalChange),
    /// Request or clear an ascent at the next usable stair.
    StairLess(bool),
    /// Request or clear a descent at the next usable stair.
    StairMore(bool),
    /// The committed cost map and goal kind, written before the first step.
    FlowCommit { costs: crate::borg_flow::BorgData, kind: i16 },
    /// Remember the grid selected for a secret-door search.
    SpasticTarget(loc),
    /// Clear the target and count the search around the arrival grid.
    SpasticSearch(loc),
    /// The Borg tried an unknown item (`borg.trying_unknown = true`, O19)
    TryingUnknown,
    /// The Borg did something that may bounce (`borg.antibounce_count++`,
    /// an `int16_t`, O19)
    Bounce,
    /// A spell or item changed the terrain or the level, so the Borg needs
    /// a new sea of runes (`borg_needs_new_sea = true`, O19)
    NeedsNewSea,
    /// A door was created around a breeder: keep doors closed
    /// (`borg.near.breeder = true`, O19)
    NearBreeder,
    /// A glyph was created here: track it (`track_glyph`, O19); the decision
    /// noted it and checked there is room
    TrackGlyph(crate::headers::z_type_h::loc),
    /// A potion of Cure Critical Wounds was drunk at this game turn
    /// (`when_last_quaff`, O19)
    LastQuaff(crate::borg::BorgTime),
    /// The panel was shifted as a precaution at this game turn
    /// (`borg.when_shift_panel`, O19)
    ShiftedPanel(crate::borg::BorgTime),
    /// The panel was shifted to find an offscreen monster
    /// (`borg.need_shift_panel = false`, O19)
    PanelFound,
    /// A fight's repeated score wrote back its target streaks
    /// (`successful_target`, `target_closest`, O20)
    FightTargets { successful: i32, closest: i32 },
    /// An attack set its shooting flag (`successful_target = n`, O20)
    SuccessfulTarget(i32),
    /// A fight left this target list in `borg_temp_*` (O20)
    TempList(Vec<(i32, i32)>),
    /// The Borg targeted this location (`target_loc`, O20)
    TargetLoc(crate::headers::z_type_h::loc),
    /// The Borg left (or entered) a store (`borg.in_shop`, O20)
    InShop(bool),
    /// The anti-bounce count starts again (`borg.antibounce_count = n`,
    /// O20)
    BounceSet(i16),
    /// The level clock starts again (`borg.time.level = t`, O20)
    LevelClock(crate::borg::BorgTime),
    /// A purchase to remember: the item's pval, tval and sval and the shop
    /// (`bought_item_*`, O20)
    Bought(crate::borg_store_buy::Deal),
    /// A sale to remember (`sold_item_*`, O20)
    Sold(crate::borg_store_buy::Deal),
    /// A purchase this big ends money scumming
    /// (`BORG_MONEY_SCUM_AMOUNT = 0`, O20)
    MoneyScumOff,
    /// A banishment removed this monster: forget it (`borg_delete_kill`
    /// after its note, which the decision wrote at the call, O20)
    ForgetKill(i32),
    /// The nasties of this kind were banished: count them again from zero
    /// (`borg_nasties_count[b] = 0`, O20)
    NastiesBanished(usize),
    /// The direction to give if the game asks for one, and that it is
    /// expected (`borg_queue_direction`, O21)
    QueueDirection(crate::borg_types::Dir),
    /// An Orb of Draining reached this object (`take->orbed = true`, O21)
    Orbed(usize),
    /// A step disarmed (or disabled) the trap on this grid
    /// (`ag->trap = false`, O21)
    TrapGone(crate::headers::z_type_h::loc),
    /// A step dug or melted: the vein list is built again
    /// (`track_vein.num = 0`, O21)
    VeinsForgotten,
    /// A step opened or melted a door: the closed-door list is built again
    /// (`track_closed.num = 0`, O21)
    ClosedDoorsForgotten,
    /// The step used the alter command (`borg.need_alter = false`, O21)
    AlterUsed,
    /// The step walked into a monster (`borg.no_alter = false`, O21)
    NoAlterUsed,
    /// A breeder-level door was closed here: track it (`track_door`, O21);
    /// the decision noted it and checked it is new and there is room
    TrackDoor(crate::headers::z_type_h::loc),
    /// A continued flow walked onto (or found gone) this object: forget it
    /// (`borg_delete_take` after its note, which the decision wrote at the
    /// call, O21)
    ForgetTake(i32),
    /// A continued flow gave up on its anti-summon grid while standing on
    /// it: wait there a while (`borg.time.antisummon = borg_t`, O21)
    Antisummon(crate::borg::BorgTime),
    /// A "SELF:" message for the update phase to react to next turn, after
    /// a light or detection (`borg_react`'s queue, O21); the decision
    /// noted it and checked there is room
    SelfMessage(Vec<u8>),
    /// A light or detection was used at this game turn (`borg.time.*`,
    /// O21)
    Stamp(Stamp, crate::borg::BorgTime),
    /// A wall detection: trust the map again (`BORG_IGNORE_MAP` cleared on
    /// every grid, O21)
    MapTrusted,
}

/// Which time stamp a [`Record::Stamp`] writes (`borg.time.*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stamp {
    CallLight,
    WizardLight,
    DetectTraps,
    DetectDoors,
    DetectWalls,
    DetectEvil,
    DetectObj,
}

/// Hand a record of an action to the executor (Track O2, O13b).
pub fn borg_record(cmds: &crate::borg_execute::CommandLog, record: Record) {
    cmds.0.borrow_mut().push_back(Entry::Record(record));
}

/// One entry of the command log: a command's keys, or a record of an action.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Entry {
    Keys(Command),
    Record(Record),
}

/// The commands and records decided and not yet applied (Track O, O6;
/// records since O13b): deciding code adds them with [`borg_execute`] and
/// [`borg_record`], which only need the state to read; [`apply_records`]
/// writes the records after each check of a think table, and
/// [`apply_commands`] queues the keys and writes the records, in order,
/// before anything reads or clears the key queue and before the Borg
/// returns to the engine or lends it the state.
#[derive(Default)]
pub struct CommandLog(std::cell::RefCell<std::collections::VecDeque<Entry>>);

impl CommandLog {
    /// Where the next entry will go: a mark for [`CommandLog::record_at`].
    pub(crate) fn mark(&self) -> usize {
        self.0.borrow().len()
    }

    /// Hand a record to the executor at a mark taken earlier, before the
    /// entries recorded since: a write the donor made before them, known
    /// only once they are recorded (Track O3, the #564 review: a continued
    /// flow's aim, before its step's records).
    pub(crate) fn record_at(&self, mark: usize, record: Record) {
        self.0.borrow_mut().insert(mark, Entry::Record(record));
    }

    /// The commands recorded and not yet queued as keys, in order (for
    /// tests: what a decision told the game).
    #[cfg(test)]
    pub(crate) fn recorded(&self) -> Vec<Command> {
        self.0.borrow().iter().filter_map(|e| match e {
            Entry::Keys(c) => Some(c.clone()),
            Entry::Record(_) => None,
        }).collect()
    }

    /// The records not yet written, in order (for tests).
    #[cfg(test)]
    pub(crate) fn records(&self) -> Vec<Record> {
        self.0.borrow().iter().filter_map(|e| match e {
            Entry::Record(r) => Some(r.clone()),
            Entry::Keys(_) => None,
        }).collect()
    }
}

/// Write one record into the Borg's records (the executor).
fn write_record(st: &mut BorgState, record: Record) {
    match record {
        Record::SpellCast(spell) => st.magic.magics[spell].times += 1,
        Record::NoRestPrep(turns) => st.borg.no_rest_prep = crate::borg::rest_prep_turns(turns),
        Record::SeeInv(turns) => st.borg.see_inv = turns,
        Record::ForgetMultiplierKill => st.borg.time.last_kill_mult = Default::default(),
        Record::Goal(change) => st.borg.goal.apply(change),
        Record::StairLess(wanted) => st.borg.stair_less = wanted,
        Record::StairMore(wanted) => st.borg.stair_more = wanted,
        Record::FlowCommit { costs, kind } => {
            crate::borg_flow::copy_data(&mut st.flow.data_flow, &costs);
            st.borg.goal.flow(kind);
        }
        Record::SpasticTarget(at) => crate::borg_flow_misc::set_spastic_target(&mut st.flow_misc, at),
        Record::SpasticSearch(at) => crate::borg_flow_misc::finish_spastic_search(&mut st.flow_misc, &mut st.cave, at),
        Record::TryingUnknown => st.borg.trying_unknown = true,
        Record::Bounce => st.borg.antibounce_count = st.borg.antibounce_count.wrapping_add(1),
        Record::NeedsNewSea => st.glyph.needs_new_sea = true,
        Record::NearBreeder => st.borg.near.breeder = true,
        Record::TrackGlyph(at) => {
            /* The donor's bound travels with the write: a full track keeps
             * its glyphs, as `if (track_glyph.num < track_glyph.size)` did. */
            if st.glyph.track.num >= st.glyph.track.size {
                return;
            }
            let n = st.glyph.track.num as usize;
            st.glyph.track.x[n] = at.x;
            st.glyph.track.y[n] = at.y;
            st.glyph.track.num += 1;
        }
        Record::LastQuaff(turn) => st.item_use.when_last_quaff = turn,
        Record::ShiftedPanel(turn) => st.borg.when_shift_panel = turn,
        Record::PanelFound => st.borg.need_shift_panel = false,
        Record::FightTargets { successful, closest } => {
            st.fight_attack.successful_target = successful;
            st.fight_attack.target_closest = closest;
        }
        Record::SuccessfulTarget(n) => st.fight_attack.successful_target = n,
        Record::TempList(list) => {
            let w = st.work.get_mut();
            w.temp_n = 0;
            for (y, x) in list {
                w.temp_push(crate::headers::z_type_h::loc { y: y, x: x });
            }
        }
        Record::TargetLoc(t) => st.projection.target_loc = t,
        Record::InShop(on) => st.borg.in_shop = on,
        Record::BounceSet(n) => st.borg.antibounce_count = n,
        Record::LevelClock(t) => st.borg.time.level = t,
        Record::Bought(deal) => crate::borg_store_buy::remember_bought(&mut st.buy, deal),
        Record::Sold(deal) => crate::borg_store_sell::remember_sold(&mut st.store_sell, deal),
        Record::MoneyScumOff => {
            st.core.cfg[crate::borg_headers::borg_h::BORG_MONEY_SCUM_AMOUNT as usize] = 0
        }
        Record::ForgetKill(i) => crate::borg_flow_kill::forget_kill(&mut st.borg, &mut st.cave, &mut st.kills, &mut st.work, i),
        Record::NastiesBanished(b) => st.kills.nasties_count[b] = 0,
        Record::QueueDirection(dir) => crate::borg_io::queue_direction(&mut st.io, dir),
        Record::Orbed(t) => st.takes.takes[t].orbed = true,
        Record::TrapGone(g) => st.cave.grid_mut(g).trap = false,
        Record::VeinsForgotten => st.flow_misc.track_vein.num = 0,
        Record::ClosedDoorsForgotten => st.flow.track_closed.num = 0,
        Record::AlterUsed => st.borg.status.need_alter = false,
        Record::NoAlterUsed => st.borg.status.no_alter = false,
        Record::ForgetTake(i) => crate::borg_flow_take::forget_take(&mut st.cave, &mut st.takes, &mut st.borg, i),
        Record::Antisummon(t) => st.borg.time.antisummon = t,
        Record::SelfMessage(text) => {
            if let Err(note) = st.msgs.push(&text) {
                crate::borg_io::borg_note(&st.log, note);
            }
        }
        Record::Stamp(which, t) => {
            let time = &mut st.borg.time;
            *match which {
                Stamp::CallLight => &mut time.call_light,
                Stamp::WizardLight => &mut time.wizard_light,
                Stamp::DetectTraps => &mut time.detect_traps,
                Stamp::DetectDoors => &mut time.detect_doors,
                Stamp::DetectWalls => &mut time.detect_walls,
                Stamp::DetectEvil => &mut time.detect_evil,
                Stamp::DetectObj => &mut time.detect_obj,
            } = t;
        }
        Record::MapTrusted => crate::borg_light::trust_map(&mut st.cave),
        Record::TrackDoor(g) => {
            let t = &mut st.flow.track_door;
            let i = t.num as usize;
            t.num += 1;
            t.x[i] = g.x;
            t.y[i] = g.y;
        }
    }
}

/// Write the records handed to the executor so far, in order, and keep the
/// commands for [`apply_commands`] (O13b): run after each check of a think
/// table, so that the next check reads the records as the donor left them.
/// The records do not depend on the keys, so writing them before the keys
/// are queued writes the same values.
pub fn apply_records(st: &mut BorgState) {
    let entries = std::mem::take(&mut *st.cmds.0.borrow_mut());
    let mut keep = std::collections::VecDeque::with_capacity(entries.len());
    for entry in entries {
        match entry {
            Entry::Record(record) => write_record(st, record),
            keys => keep.push_back(keys),
        }
    }
    // Writing a record hands nothing to the executor, so the log is empty.
    *st.cmds.0.borrow_mut() = keep;
}

/// Queue the keys of the commands recorded so far and write the records,
/// in order (each as the donor's call site queued or wrote them, keys
/// through `borg_keypress`).
pub fn apply_commands(st: &mut BorgState) {
    // Taken all at once: `borg_keypress` applies pending commands first,
    // and finds none.
    let entries = std::mem::take(&mut *st.cmds.0.borrow_mut());
    for entry in entries {
        match entry {
            Entry::Keys(cmd) => {
                for k in command_keys(cmd) {
                    borg_keypress(st, k);
                }
            }
            Entry::Record(record) => write_record(st, record),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// After a check, the records are written and the commands stay for
    /// the executor, in their order (O13b).
    #[test]
    fn a_check_writes_its_records_and_keeps_its_commands() {
        let mut st = BorgState::default();
        borg_execute(&st.cmds, Command::Hold);
        borg_record(&st.cmds, Record::NoRestPrep(21000));
        borg_execute(&st.cmds, Command::Escape);
        apply_records(&mut st);
        assert_eq!(st.borg.no_rest_prep, 21000);
        assert_eq!(st.cmds.recorded(), vec![Command::Hold, Command::Escape]);
        assert!(st.cmds.records().is_empty());
    }

    /// A record waits in the log with the commands and is written, in
    /// order, when the executor applies the log (O13b).
    #[test]
    fn records_are_written_when_the_log_is_applied() {
        let mut st = BorgState::default();
        borg_record(&st.cmds, Record::NoRestPrep(11000));
        borg_record(&st.cmds, Record::SeeInv(18000));
        borg_record(&st.cmds, Record::NoRestPrep(3000));
        assert_eq!(st.cmds.records(), vec![Record::NoRestPrep(11000), Record::SeeInv(18000), Record::NoRestPrep(3000)]);
        assert!(st.cmds.recorded().is_empty());
        assert_eq!((st.borg.no_rest_prep, st.borg.see_inv), (0, 0));
        apply_commands(&mut st);
        assert_eq!((st.borg.no_rest_prep, st.borg.see_inv), (3000, 18000));
        assert!(st.cmds.records().is_empty());
    }

    /// The O19 records write the Borg's flags as the donor's assignments
    /// did, when the executor applies them.
    #[test]
    fn the_flag_records_write_the_donors_assignments() {
        let mut st = BorgState::default();
        st.glyph.track.init(4);
        st.borg.antibounce_count = i16::MAX;
        st.borg.need_shift_panel = true;
        let here = crate::headers::z_type_h::loc { x: 7, y: 3 };
        for r in [Record::TryingUnknown, Record::Bounce, Record::NeedsNewSea, Record::NearBreeder,
                  Record::TrackGlyph(here), Record::LastQuaff(1234), Record::ShiftedPanel(99), Record::PanelFound] {
            borg_record(&st.cmds, r);
        }
        assert!(!st.borg.trying_unknown && !st.glyph.needs_new_sea && !st.borg.near.breeder);
        apply_records(&mut st);
        assert!(st.borg.trying_unknown && st.glyph.needs_new_sea && st.borg.near.breeder);
        assert_eq!(st.borg.antibounce_count, i16::MIN, "an int16_t counter wraps");
        assert_eq!((st.glyph.track.num, st.glyph.track.x[0], st.glyph.track.y[0]), (1, 7, 3));
        assert_eq!(st.item_use.when_last_quaff, 1234);
        assert_eq!(st.borg.when_shift_panel, 99);
        assert!(!st.borg.need_shift_panel);
    }

    /// A glyph record on a full track writes nothing, as the donor's bound
    /// `track_glyph.num < track_glyph.size` did (#551 review, S2).
    #[test]
    fn a_glyph_record_on_a_full_track_writes_nothing() {
        let mut st = BorgState::default();
        st.glyph.track.init(1);
        let at = crate::headers::z_type_h::loc { x: 7, y: 3 };
        let later = crate::headers::z_type_h::loc { x: 9, y: 5 };
        borg_record(&st.cmds, Record::TrackGlyph(at));
        borg_record(&st.cmds, Record::TrackGlyph(later));
        apply_records(&mut st);
        assert_eq!((st.glyph.track.num, st.glyph.track.x.clone(), st.glyph.track.y.clone()), (1, vec![7], vec![3]));
    }

    /// The O20 fight records write what the donor's attack and defence
    /// performs wrote, in order, when the executor applies them.
    #[test]
    fn the_fight_records_write_the_donors_assignments() {
        use crate::borg_goal::GoalChange;
        use crate::headers::z_type_h::loc;
        let mut st = BorgState::default();
        st.borg.goal.set_waiting(true);
        let at = loc { x: 12, y: 4 };
        for r in [
            Record::FightTargets { successful: 3, closest: 1 },
            Record::TempList(vec![(2, 5), (6, 9)]),
            Record::Goal(GoalChange::Waiting(false)),
            Record::Goal(GoalChange::Aim(at)),
            Record::TargetLoc(at),
            Record::SuccessfulTarget(-1),
        ] {
            borg_record(&st.cmds, r);
        }
        assert_eq!(st.fight_attack.successful_target, 0, "nothing is written before the executor runs");
        apply_records(&mut st);
        assert_eq!((st.fight_attack.successful_target, st.fight_attack.target_closest), (-1, 1));
        assert_eq!(st.work.get().temp_n, 2);
        assert_eq!((st.work.get().temp_at(0), st.work.get().temp_at(1)), ((2, 5), (6, 9)));
        assert!(!st.borg.goal.waiting);
        assert_eq!((st.borg.goal.g.x, st.borg.goal.g.y), (12, 4));
        assert_eq!((st.projection.target_loc.x, st.projection.target_loc.y), (12, 4));
    }

    /// The O20 store records write what the donor's purchase, sale and
    /// money scum wrote, when the executor applies them.
    #[test]
    fn the_store_records_write_the_donors_assignments() {
        use crate::borg_store_buy::Deal;
        let mut st = BorgState::default();
        st.core.cfg = crate::borg_init::BORG_SETTINGS.iter().map(|s| s.default_value).collect();
        st.core.cfg[crate::borg_headers::borg_h::BORG_MONEY_SCUM_AMOUNT as usize] = 500;
        st.borg.in_shop = true;
        st.borg.antibounce_count = 7;
        st.buy.bought_item_nxt = 9;
        let deal = Deal { pval: 1, tval: 2, sval: 3, store: 4 };
        for r in [
            Record::Bought(deal),
            Record::Sold(deal),
            Record::InShop(false),
            Record::BounceSet(1),
            Record::LevelClock(1),
            Record::MoneyScumOff,
        ] {
            borg_record(&st.cmds, r);
        }
        assert!(st.borg.in_shop, "nothing is written before the executor runs");
        apply_records(&mut st);
        assert!(!st.borg.in_shop);
        assert_eq!((st.borg.antibounce_count, st.borg.time.level), (1, 1));
        assert_eq!(st.core.cfg[crate::borg_headers::borg_h::BORG_MONEY_SCUM_AMOUNT as usize], 0);
        /* the bought list wraps at 9, as the donor's did */
        assert_eq!((st.buy.bought_item_nxt, st.buy.bought_item_tval[0], st.buy.bought_item_store[0]), (1, 2, 4));
        assert_eq!((st.store_sell.sold_item_nxt, st.store_sell.sold_item_sval[0], st.store_sell.sold_item_pval[0]), (1, 3, 1));
    }

    #[test]
    fn a_steps_records_write_the_donors_assignments() {
        use crate::headers::z_type_h::loc;
        let mut st = crate::test_state::warrior_in_a_room();
        let g = loc { x: 3, y: 4 };
        st.cave.grid_mut(g).trap = true;
        st.flow.track_door.init(4);
        st.flow.track_closed.init(4);
        st.flow.track_closed.num = 2;
        st.flow_misc.track_vein.init(4);
        st.flow_misc.track_vein.num = 3;
        st.borg.status.need_alter = true;
        st.borg.status.no_alter = true;
        st.takes.takes = vec![Default::default(); 4];
        for r in [
            Record::QueueDirection(crate::borg_types::Dir(6)),
            Record::Orbed(2),
            Record::TrapGone(g),
            Record::VeinsForgotten,
            Record::ClosedDoorsForgotten,
            Record::AlterUsed,
            Record::NoAlterUsed,
            Record::TrackDoor(g),
        ] {
            borg_record(&st.cmds, r);
        }
        assert!(st.cave.grid(g).trap, "nothing is written before the executor runs");
        apply_records(&mut st);
        assert!(st.io.confirm_target);
        assert_eq!(crate::borg_io::borg_get_queued_direction(&mut st), crate::borg_types::Dir(6).key());
        assert!(st.takes.takes[2].orbed && !st.takes.takes[1].orbed);
        assert!(!st.cave.grid(g).trap);
        assert_eq!((st.flow_misc.track_vein.num, st.flow.track_closed.num), (0, 0));
        assert!(!st.borg.status.need_alter && !st.borg.status.no_alter);
        assert_eq!((st.flow.track_door.num, st.flow.track_door.x[0], st.flow.track_door.y[0]), (1, 3, 4));
    }

    #[test]
    fn a_banishments_records_forget_the_monster_after_the_check() {
        let mut st = crate::test_state::warrior_in_a_room();
        st.kills.kills[1] = crate::borg_flow_kill::BorgKill::BLANK;
        st.kills.kills[2].r_idx = crate::borg_types::RaceIdx(1);
        st.kills.kills[2].pos = crate::headers::z_type_h::loc { x: 3, y: 4 };
        st.kills.cnt = 1;
        st.kills.nasties_count = [5; 7];
        crate::borg_flow_kill::forget_after_check(&st.log, &st.cmds, &st.kills, 2);
        /* an already wiped kill is neither noted nor forgotten again */
        crate::borg_flow_kill::forget_after_check(&st.log, &st.cmds, &st.kills, 1);
        borg_record(&st.cmds, Record::NastiesBanished(3));
        assert_eq!(st.cmds.0.borrow().len(), 2);
        assert_eq!(st.kills.cnt, 1, "nothing is written before the executor runs");
        apply_records(&mut st);
        assert_eq!(st.kills.kills[2].r_idx, crate::borg_types::RaceIdx(0));
        assert_eq!(st.kills.cnt, 0);
        assert_eq!(st.kills.nasties_count[3], 0);
        assert_eq!(st.kills.nasties_count[2], 5);
        assert!(st.work.get().wipe, "the danger is recalculated");
    }

    fn keys(s: &[u8]) -> Vec<keycode_t> {
        s.iter().map(|&c| keycode_t::from(c)).collect()
    }

    /// Every command whose keys need no engine table, against the key
    /// list the donor queued at its call sites.
    #[test]
    fn commands_queue_the_donors_literal_keys() {
        let cases: Vec<(Command, Vec<keycode_t>)> = vec![
            (Command::Escape, vec![ESCAPE]),
            (Command::ClearMessage, keys(b" ")),
            (Command::Accept, vec![KC_ENTER]),
            (Command::Yes, keys(b"y")),
            (Command::No, keys(b"n")),
            (Command::Inscribe, keys(b"{")),
            (Command::Inscription(b"borg ignore".to_vec()), keys(b"borg ignore")),
            (Command::Uninscribe, keys(b"}")),
            (Command::Drop, keys(b"d")),
            (Command::ChooseWare(b'c'), keys(b"c")),
            (Command::Purchase, keys(b"p")),
            (Command::Sell, keys(b"s")),
            (Command::RestTurns(75), [keys(b"R75"), vec![KC_ENTER]].concat()),
            (Command::RestTurns(100), [keys(b"R100"), vec![KC_ENTER]].concat()),
            (Command::RestTurns(9), [keys(b"R9"), vec![KC_ENTER]].concat()),
            (Command::RestMode(b'&'), [keys(b"R&"), vec![KC_ENTER]].concat()),
            (Command::RestMode(b'*'), [keys(b"R*"), vec![KC_ENTER]].concat()),
            (Command::IgnoreFloor, keys(b"k-aa")),
            (Command::Quantity(1), [keys(b"1"), vec![KC_ENTER]].concat()),
            (Command::Quantity(12), [keys(b"12"), vec![KC_ENTER]].concat()),
            (Command::QuantityAll, [keys(b"*"), vec![KC_ENTER]].concat()),
            (Command::TargetPick(b't'), keys(b"*t")),
            (Command::TargetPick(b'5'), keys(b"*5")),
            (Command::MonsterSymbol(keycode_t::from(b'h')), keys(b"h")),
            (Command::MonsterSymbol(-3i8 as keycode_t), vec![-3i8 as keycode_t]),
            (Command::LocatePanel(Dir(6)), keys(b"L6")),
            (Command::Direction(Dir(7)), keys(b"7")),
            (Command::Alter(Dir(2)), keys(b"+2")),
            (Command::UseTarget, keys(b"5")),
            (Command::Hold, keys(b",")),
            (Command::ChooseEffect(EffectChoice(-1 + 1)), keys(b"b")),
            (Command::ChooseEffect(EffectChoice(2)), keys(b"d")),
            (Command::Move(Dir(3)), keys(b"3")),
            (Command::Walk(Dir(4)), keys(b";4")),
            (Command::Tunnel(Dir(8)), keys(b"T8")),
            (Command::AlterStart, keys(b"+")),
            (Command::Open, keys(b"o")),
            (Command::Close, keys(b"c")),
            (Command::Disarm, keys(b"D")),
            (Command::StayInPlace, keys(b"5")),
            (Command::GoUp, keys(b"<")),
            (Command::GoDown, keys(b">")),
            (Command::SaveGame, keys(b"^S")),
            (Command::RevertShape, keys(b"vr")),
            (Command::Suicide, keys(b"Qy@")),
            (Command::NewCharacter, keys(b"ny")),
            (Command::RandomName, [keys(b"*"), vec![KC_ENTER]].concat()),
        ];
        for (cmd, expected) in cases {
            assert_eq!(literal_keys(cmd.clone()), Some(expected), "{cmd:?}");
        }
    }

    /// Patched carry 0152 (official Angband `9e4fdff`, Adam Goodman): the
    /// four device commands carry a repeat count of one, so a failed use is
    /// one game turn and the Borg looks again. The C fixture queued 2 keys
    /// before and 5 after for a staff or rod.
    #[test]
    fn device_commands_carry_a_repeat_count_of_one() {
        let _table = crate::test_state::warrior_in_a_room(); // loads the knowledge table
        let count = vec![key(b'0'), key(b'1'), KC_ENTER];
        // (The item letters come from the game's table, which the
        // engine-free tests do not load: they read as zero here, and the
        // test compares the command keys, not the letters.)
        let bare = |c: u8, l: keycode_t| vec![key(c), l];
        let pick = |c: u8, l: keycode_t| if cfg!(feature = "vanilla-angband") { bare(c, l) } else { [count.clone(), bare(c, l)].concat() };
        assert_eq!(command_keys(Command::Zap(Slot(2))), pick(b'z', letter(2)));
        assert_eq!(command_keys(Command::Use(Slot(2))), pick(b'u', letter(2)));
        assert_eq!(command_keys(Command::Aim(Slot(2))), pick(b'a', letter(2)));
        assert_eq!(command_keys(Command::Activate(Slot(inven_wield() + 1))), pick(b'A', letter(1)));
        // The attack's unknown-device tries are bare in the C carry too
        assert_eq!(command_keys(Command::ZapUnknown(Slot(2))), bare(b'z', letter(2)));
        assert_eq!(command_keys(Command::AimUnknown(Slot(2))), bare(b'a', letter(2)));
        // The other item commands are untouched: they do not repeat
        assert_eq!(command_keys(Command::Quaff(Slot(2))), bare(b'q', letter(2)));
        assert_eq!(command_keys(Command::Read(Slot(2))), bare(b'r', letter(2)));
        assert_eq!(command_keys(Command::Eat(Slot(2))), bare(b'E', letter(2)));
        // 2 keys before the carry, 5 after (the C fixture's count)
        assert_eq!(command_keys(Command::Use(Slot(2))).len(), if cfg!(feature = "vanilla-angband") { 2 } else { 5 });
    }

    #[test]
    fn target_walks_diagonals_then_straight() {
        let from = loc { x: 10, y: 10 };
        assert_eq!(target_keys(from, loc { x: 13, y: 11 }, false), keys(b"*p3665"));
        assert_eq!(target_keys(from, loc { x: 8, y: 14 }, true), keys(b"*p1122m5"));
        assert_eq!(target_keys(from, loc { x: 12, y: 7 }, false), keys(b"*p9985"));
        assert_eq!(target_keys(from, loc { x: 9, y: 9 }, false), keys(b"*p75"));
        assert_eq!(target_keys(from, from, false), keys(b"*p5"));
        assert_eq!(target_keys(from, loc { x: 6, y: 10 }, false), keys(b"*p44445"));
    }
}
