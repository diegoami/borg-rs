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
use crate::engine;
use crate::headers::ui_event_h::keycode_t;
use crate::state::BorgState;

/// One thing the Borg tells the game, in the Borg's terms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Cancel a prompt, a menu or a pending command.
    Escape,
    /// Quaff the potion in this pack slot.
    Quaff(i32),
    /// Read the scroll in this pack slot.
    Read(i32),
    /// Eat the food in this pack slot.
    Eat(i32),
    /// Zap the rod in this pack slot.
    Zap(i32),
    /// Use the staff in this pack slot.
    Use(i32),
    /// Aim the wand in this pack slot.
    Aim(i32),
    /// Activate the equipment in this item slot (an equipment slot).
    Activate(i32),
    /// Wear or wield the item in this item slot (pack letter).
    Wear(i32),
    /// Wear the backup swap in this pack slot. C reads the byte before the
    /// letter array for slot -1 (an armour swap with no weapon swap,
    /// docs/c-bugs.md): that byte is padding, so the key is 0 and
    /// `borg_keypress` notes `BAD KEY`.
    WearBackup(i32),
    /// Take off the equipment in this item slot.
    TakeOff(i32),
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
    ChooseItem(i32),
    /// Cast the spell at this offset of the book at this pack slot (`m`).
    Cast { book: i32, spell: i32 },
    /// Start studying from the book at this pack slot (`G`).
    Study(i32),
    /// Choose the spell at this offset of a book's menu.
    ChooseSpell(i32),
    /// Answer a direction prompt by targeting (C's comment: target self:
    /// `*`, `t`).
    TargetSelf,
    /// Answer a monster prompt with this monster symbol.
    MonsterSymbol(u8),
    /// Refuel the light from this pack slot (`F`).
    Refuel(i32),
    /// Answer a direction prompt with this direction (`'0' + dir`).
    Direction(i32),
    /// Accept the highlighted choice or end a text prompt (Enter).
    Accept,
    /// Answer a yes/no prompt with yes.
    Yes,
    /// Start inscribing an item; the item and the text follow.
    Inscribe,
    /// The text of an inscription.
    Inscription(Vec<u8>),
    /// Start removing an inscription; the item follows.
    Uninscribe,
    /// Answer an item prompt with this pack slot.
    ChoosePack(i32),
    /// Answer an item prompt with this equipment slot (an item slot), first
    /// switching the prompt to the equipment (`/`) when `switch`.
    ChooseEquip { slot: i32, switch: bool },
    /// Answer an item prompt with this quiver slot (an item slot), first
    /// switching the prompt to the quiver (`|`) when `switch`.
    ChooseQuiver { slot: i32, switch: bool },
}

/// `all_letters_nohjkl[i]` as a key (a C `char`, sign-extended).
fn letter(i: i32) -> keycode_t {
    engine::all_letters_nohjkl(i) as i8 as keycode_t
}

fn key(c: u8) -> keycode_t {
    keycode_t::from(c)
}

/// The quiver digit of an item slot, as the donor computed it.
fn quiver_digit(slot: i32) -> keycode_t {
    (i32::from(b'0') + (slot - quiver_start())) as keycode_t
}

/// The keys of one command, in queue order.
pub fn command_keys(cmd: Command) -> Vec<keycode_t> {
    match cmd {
        Command::Escape => vec![ESCAPE],
        Command::Quaff(i) => vec![key(b'q'), letter(i)],
        Command::Read(i) => vec![key(b'r'), letter(i)],
        Command::Eat(i) => vec![key(b'E'), letter(i)],
        Command::Zap(i) => vec![key(b'z'), letter(i)],
        Command::Use(i) => vec![key(b'u'), letter(i)],
        Command::Aim(i) => vec![key(b'a'), letter(i)],
        Command::Activate(i) => vec![key(b'A'), letter(i - inven_wield())],
        Command::Wear(i) => vec![key(b'w'), letter(i)],
        Command::WearBackup(i) => vec![key(b'w'), if i == -1 { 0 } else { letter(i) }],
        Command::TakeOff(i) => vec![key(b't'), letter(i - inven_wield())],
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
        Command::ChooseItem(i) => {
            if i < inven_wield() {
                vec![letter(i)]
            } else if i < quiver_start() {
                vec![key(b'/'), letter(i - inven_wield())]
            } else {
                vec![key(b'|'), quiver_digit(i)]
            }
        }
        Command::Cast { book, spell } => vec![key(b'm'), letter(book), letter(spell)],
        Command::Study(book) => vec![key(b'G'), letter(book)],
        Command::ChooseSpell(spell) => vec![letter(spell)],
        Command::TargetSelf => vec![key(b'*'), key(b't')],
        Command::MonsterSymbol(c) => vec![key(c)],
        Command::Refuel(i) => vec![key(b'F'), letter(i)],
        Command::Direction(dir) => vec![(dir + i32::from(b'0')) as keycode_t],
        Command::Accept => vec![KC_ENTER],
        Command::Yes => vec![key(b'y')],
        Command::Inscribe => vec![key(b'{')],
        // borg_keypresses: each byte as a C `char`, sign-extended.
        Command::Inscription(text) => text.iter().map(|&c| c as i8 as i32 as keycode_t).collect(),
        Command::Uninscribe => vec![key(b'}')],
        Command::ChoosePack(i) => vec![letter(i)],
        Command::ChooseEquip { slot, switch } => {
            let mut keys = if switch { vec![key(b'/')] } else { vec![] };
            keys.push(letter(slot - inven_wield()));
            keys
        }
        Command::ChooseQuiver { slot, switch } => {
            let mut keys = if switch { vec![key(b'|')] } else { vec![] };
            keys.push(quiver_digit(slot));
            keys
        }
    }
}

/// Queue the keys of one command (the executor).
pub fn borg_execute(st: &mut BorgState, cmd: Command) {
    for k in command_keys(cmd) {
        borg_keypress(st, k);
    }
}
