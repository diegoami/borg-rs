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

use crate::borg_io::{borg_keypress, ESCAPE};
use crate::borg_item::inven_wield;
use crate::engine;
use crate::headers::ui_event_h::keycode_t;
use crate::state::BorgState;

/// One thing the Borg tells the game, in the Borg's terms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    /// Answer an item prompt with this pack slot.
    ChoosePack(i32),
}

/// `all_letters_nohjkl[i]` as a key (a C `char`, sign-extended).
fn letter(i: i32) -> keycode_t {
    engine::all_letters_nohjkl(i) as i8 as keycode_t
}

fn key(c: u8) -> keycode_t {
    keycode_t::from(c)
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
        Command::ChoosePack(i) => vec![letter(i)],
    }
}

/// Queue the keys of one command (the executor).
pub fn borg_execute(st: &mut BorgState, cmd: Command) {
    for k in command_keys(cmd) {
        borg_keypress(st, k);
    }
}
