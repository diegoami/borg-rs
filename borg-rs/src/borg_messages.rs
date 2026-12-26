//! Port of `borg-messages.c`: read and parse the messages that come from
//! the game.
//!
//! Copyright (c) 1997 Ben Harrison, James E. Wilson, Robert A. Koeneke
//! Copyright (c) 2007-9 Andi Sidwell, Chris Carr, Ed Graham, Erik Osheim
//!
//! This work is free software; you can redistribute it and/or modify it
//! under the terms of either:
//!
//! a) the GNU General Public License as published by the Free Software
//!    Foundation, version 2, or
//!
//! b) the "Angband License":
//!    This software may be copied and distributed for educational, research,
//!    and not for profit purposes provided that this copyright and statement
//!    are included in all such copies.  Other copyrights may also apply.
//!
//! The message queue that borg-messages.c defines (`borg_msg_*`) lives in
//! `borg_messages_react::MsgState` (`st.msgs`); this file allocates and
//! frees it. Its own globals and file statics (`borg_match`, the message
//! tables, the `borg_parse` buffer) live in `MessagesState`
//! (`st.messages`).
//!
//! Texts are byte strings without their NUL. Where C formats into a fixed
//! buffer with `strnfmt` the same truncation is applied (`strnfmt_s`).

use crate::borg::BorgTemp;
use crate::borg_execute::{borg_execute, Command};
use crate::borg_io::{borg_flush, borg_note, borg_note_bytes, borg_what_text};
use crate::borg_messages_react::{borg_react, borg_react_prompted};
use crate::borg_util::borg_trim;
use crate::borg_headers::borg_h::BORG_VERBOSE;
use crate::borg_headers::borg_trait_h::{
    BI_CDEPTH, BI_CLEVEL, BI_ISCONFUSED, BI_ISFORGET, BI_ISIMAGE, BI_LIGHT,
};
use crate::headers::list_message_h::{MSG_FLEE, MSG_GENERIC, MSG_KILL};
use crate::headers::list_mon_message_h::{
    MON_MSG_0, MON_MSG_10, MON_MSG_20, MON_MSG_35, MON_MSG_50, MON_MSG_75, MON_MSG_95,
    MON_MSG_DISAPPEAR, MON_MSG_MAX,
};
use crate::headers::list_options_h::OPT_cheat_live;
use crate::headers::list_terrain_h::{
    FEAT_BROKEN, FEAT_GRANITE, FEAT_MAGMA, FEAT_MAGMA_K, FEAT_OPEN, FEAT_PERM, FEAT_QUARTZ,
    FEAT_QUARTZ_K, FEAT_RUBBLE,
};
use crate::headers::ui_event_h::keypress;
use crate::headers::z_type_h::loc;
use crate::state::BorgState;
use crate::{borg_flow_kill, engine};

/// `GOAL_KILL` (borg-flow.h): the goal is a monster.
const GOAL_KILL: i32 = 1;

/// `COLOUR_DARK` (z-color.h)
const COLOUR_DARK: u8 = 0;

/// Size of the `borg_parse` buffer (`static char buf[1024]`).
const PARSE_BUF_SIZE: usize = 1024;

/// One message pattern (`struct borg_read_message`): up to three parts
/// that must all appear in a message (`None` = NULL). The C arrays end in
/// an entry whose `p1` is NULL; it is kept (`p1: None`) and the scans stop
/// at the first such entry, as in C.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ReadMessage {
    pub p1: Option<Vec<u8>>,
    pub p2: Option<Vec<u8>>,
    pub p3: Option<Vec<u8>>,
}

/// An entry of a spell table: a pattern and the monster spell it reports,
/// the donor's `index[i]` of `struct borg_read_messages`. The hit-by table
/// holds patterns only: the donor stores a blow's message type there, which
/// nothing reads (#510).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct SpellMessage {
    pub pattern: ReadMessage,
    pub spell: crate::borg_types::MonSpellIdx,
}

/// An entry of a message table, seen as its pattern (#510).
pub trait MessagePattern: Default {
    fn pattern(&self) -> &ReadMessage;
}

impl MessagePattern for ReadMessage {
    fn pattern(&self) -> &ReadMessage {
        self
    }
}

impl MessagePattern for SpellMessage {
    fn pattern(&self) -> &ReadMessage {
        &self.pattern
    }
}

/// borg-messages.c globals and file statics.
pub struct MessagesState {
    /// `borg_match`: a message containing this text cancels the Borg
    /// (`char[128]`, NUL-terminated; empty = off)
    pub match_: [u8; 128],
    /// `len` (static in `borg_parse`): bytes of `parse_buf` in use
    pub parse_len: i32,
    /// `buf` (static in `borg_parse`): the message being collected
    /// (1024 bytes)
    pub parse_buf: Vec<u8>,
    /// `suffix_pain`: monster pain and status message endings (`None` =
    /// NULL)
    pub suffix_pain: Option<Vec<Vec<u8>>>,
    /// `suffix_hit_by`: the ways monsters hit the player (`None` = NULL
    /// `messages`)
    pub hit_by: Option<Vec<ReadMessage>>,
    /// `spell_msgs`: monster spells seen being cast
    pub spell: Option<Vec<SpellMessage>>,
    /// `spell_invis_msgs`: monster spells cast unseen
    pub spell_invis: Option<Vec<SpellMessage>>,
}

impl Default for MessagesState {
    fn default() -> Self {
        let mut match_ = [0u8; 128];
        match_[..15].copy_from_slice(b"plain gold ring");
        MessagesState {
            match_,
            parse_len: 0,
            parse_buf: vec![0; PARSE_BUF_SIZE],
            suffix_pain: None,
            hit_by: None,
            spell: None,
            spell_invis: None,
        }
    }
}

/// Methods of killing a monster (`prefix_kill`, order not important).
///
/// See "mon_take_hit()" for details.
const PREFIX_KILL: [&[u8]; 3] = [b"You have killed ", b"You have slain ", b"You have destroyed "];

/// Methods of monster death (`suffix_died`, order not important).
///
/// See "project_m()", "do_cmd_fire()", "mon_take_hit()" for details.
const SUFFIX_DIED: [&[u8]; 17] = [
    b" die.",
    b" dies.",
    b" is destroyed.",
    b" are destroyed.",
    b" is destroyed!",
    b" are destroyed!",
    b" shrivel away in the light!",
    b" shrivels away in the light!",
    b" dissolve!",
    b" dissolves!",
    b" scream of agony!",
    b" screams of agony!",
    b" disintegrate!",
    b" disintegrates!",
    b" freeze and shatter!",
    b" freezes and shatters!",
    b" is drained dry!",
];

/// `suffix_blink`
const SUFFIX_BLINK: [&[u8]; 5] = [
    b" disappears!",             // from teleport other
    b" intones strange words.",  // from polymorph spell
    b" teleports away.",         // RF6_TPORT
    b" blinks.",                 // RF6_BLINK
    b" makes a soft 'pop'.",
];

/// Spontaneous level feelings (`prefix_feeling_danger`, order important).
///
/// See "do_cmd_feeling()" for details.
const PREFIX_FEELING_DANGER: [&[u8]; 10] = [
    b"You are still uncertain about this place",
    b"Omens of death haunt this place",
    b"This place seems murderous",
    b"This place seems terribly dangerous",
    b"You feel anxious about this place",
    b"You feel nervous about this place",
    b"This place does not seem too risky",
    b"This place seems reasonably safe",
    b"This seems a tame, sheltered place",
    b"This seems a quiet, peaceful place",
];

/// `suffix_feeling_stuff`
const SUFFIX_FEELING_STUFF: [&[u8]; 11] = [
    b"Looks like any other level.",
    b"you sense an item of wondrous power!",
    b"there are superb treasures here.",
    b"there are excellent treasures here.",
    b"there are very good treasures here.",
    b"there are good treasures here.",
    b"there may be something worthwhile here.",
    b"there may not be much interesting here.",
    b"there aren't many treasures here.",
    b"there are only scraps of junk here.",
    b"there is naught but cobwebs here.",
];

/// `borg_msg_repository` (from list-mon-message.h): `(msg, type)` for
/// every `MON_MSG_*` up to and including `MON_MSG_MAX`.
const MON_MSG_REPOSITORY: [(&[u8], u32); 63] = [
    (b"[is|are] hurt.", MSG_GENERIC),
    (b"die[s].", MSG_KILL),
    (b"[is|are] destroyed.", MSG_KILL),
    (b"resist[s] a lot.", MSG_GENERIC),
    (b"[is|are] hit hard.", MSG_GENERIC),
    (b"resist[s].", MSG_GENERIC),
    (b"[is|are] immune.", MSG_GENERIC),
    (b"resist[s] somewhat.", MSG_GENERIC),
    (b"[is|are] unaffected!", MSG_GENERIC),
    (b"spawn[s]!", MSG_GENERIC),
    (b"look[s] healthier.", MSG_GENERIC),
    (b"fall[s] asleep!", MSG_GENERIC),
    (b"wake[s] up.", MSG_GENERIC),
    (b"cringe[s] from the light!", MSG_GENERIC),
    (b"shrivel[s] away in the light!", MSG_KILL),
    (b"lose[s] some skin!", MSG_GENERIC),
    (b"dissolve[s]!", MSG_KILL),
    (b"catch[es] fire!", MSG_GENERIC),
    (b"[is|are] badly frozen.", MSG_GENERIC),
    (b"shudder[s].", MSG_GENERIC),
    (b"change[s]!", MSG_GENERIC),
    (b"disappear[s]!", MSG_GENERIC),
    (b"[is|are] even more stunned.", MSG_GENERIC),
    (b"[is|are] stunned.", MSG_GENERIC),
    (b"[is|are] no longer stunned.", MSG_GENERIC),
    (b"look[s] more confused.", MSG_GENERIC),
    (b"look[s] confused.", MSG_GENERIC),
    (b"[is|are] no longer confused.", MSG_GENERIC),
    (b"look[s] more slowed.", MSG_GENERIC),
    (b"look[s] slowed.", MSG_GENERIC),
    (b"speed[s] up.", MSG_GENERIC),
    (b"look[s] even faster!", MSG_GENERIC),
    (b"start[s] moving faster.", MSG_GENERIC),
    (b"slow[s] down.", MSG_GENERIC),
    (b"look[s] more terrified!", MSG_GENERIC),
    (b"flee[s] in terror!", MSG_FLEE),
    (b"[is|are] no longer afraid.", MSG_GENERIC),
    (b"[is|are] frozen to the spot!", MSG_GENERIC),
    (b"can move again.", MSG_GENERIC),
    (b"seem[s] less magical!", MSG_GENERIC),
    (b"seem[s] magical again.", MSG_GENERIC),
    (b"falls under your spell!", MSG_GENERIC),
    (b"is no longer under your control.", MSG_GENERIC),
    (b"shimmers for a moment.", MSG_GENERIC),
    (b"You hear [a|several] scream[|s] of agony!", MSG_KILL),
    (b"disintegrate[s]!", MSG_KILL),
    (b"freeze[s] and shatter[s]!", MSG_KILL),
    (b"lose[s] some mana!", MSG_GENERIC),
    (b"look[s] briefly puzzled.", MSG_GENERIC),
    (b"maintain[s] the same shape.", MSG_GENERIC),
    (b"[is|are] unharmed.", MSG_GENERIC),
    (b"appear[s]!", MSG_GENERIC),
    (b"There is a puff of smoke!", MSG_GENERIC),
    (b"[is|are] embedded in rock!", MSG_KILL),
    (b"wail[s] out in pain!", MSG_GENERIC),
    (b"", MSG_GENERIC),
    (b"", MSG_GENERIC),
    (b"", MSG_GENERIC),
    (b"", MSG_GENERIC),
    (b"", MSG_GENERIC),
    (b"", MSG_GENERIC),
    (b"", MSG_GENERIC),
    (b"", MSG_GENERIC),
];

// ---------------------------------------------------------------------------
// C string helpers

/// The C string in `buf` (up to the first NUL). Panics if there is none
/// (C would read past the buffer).
fn cstr(buf: &[u8]) -> &[u8] {
    let n = buf.iter().position(|&c| c == 0).expect("unterminated C string");
    &buf[..n]
}

/// `prefix(s, t)` (z-util.c)
fn prefix(s: &[u8], t: &[u8]) -> bool {
    s.starts_with(t)
}

/// `suffix(s, t)` (z-util.c)
fn suffix(s: &[u8], t: &[u8]) -> bool {
    s.ends_with(t)
}

/// `streq(s, t)`
fn streq(s: &[u8], t: &[u8]) -> bool {
    s == t
}

/// `strstr(hay, needle)` as an offset (an empty needle matches at 0).
fn strstr(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    hay.windows(needle.len()).position(|w| w == needle)
}

/// A `%s` argument of `vstrnfmt` (z-form.c): copied into a 1024-byte
/// buffer first, so at most 1023 bytes.
fn fmt_arg(s: &[u8]) -> &[u8] {
    &s[..s.len().min(1023)]
}

/// `strnfmt(dst, max, "%s", src)` (z-form.c): copies the text until
/// `max - 1` bytes are written, then a NUL; returns the bytes written.
/// With `max == 0` nothing stops the copy (as in C, where `max - 1` wraps);
/// a text longer than `dst` then panics where C overflows the buffer.
fn strnfmt_s(dst: &mut [u8], max: usize, src: &[u8]) -> usize {
    let mut n = 0;
    for &c in fmt_arg(src) {
        if n == max.wrapping_sub(1) {
            break;
        }
        dst[n] = c;
        n += 1;
    }
    dst[n] = 0;
    n
}

/// `strnfmt(who, max, "%s", src)` into the 256-byte `who` of
/// `borg_parse_aux`; returns the text.
fn who_text(max: usize, src: &[u8]) -> Vec<u8> {
    let mut who = [0u8; 256];
    let n = strnfmt_s(&mut who, max, src);
    who[..n].to_vec()
}

/// `strnfmt(buf, 256, "<head>%s", who)`: the text cut at 255 bytes.
fn tagged(head: &[u8], who: &[u8]) -> Vec<u8> {
    let mut v = head.to_vec();
    v.extend_from_slice(fmt_arg(who));
    v.truncate(255);
    v
}

/// `size_t` of a C `int` expression (negative values wrap, as in C).
fn size_of_int(v: i32) -> usize {
    v as isize as usize
}

/// `borg_message_contains`: every part of the pattern appears in `value`.
fn borg_message_contains(value: &[u8], message: &ReadMessage) -> bool {
    let has = |p: &Option<Vec<u8>>| strstr(value, p.as_deref().expect("message part")).is_some();
    has(&message.p1)
        && (message.p2.is_none() || has(&message.p2))
        && (message.p3.is_none() || has(&message.p3))
}

/// The entries of a pattern table up to its NULL end (C loops `for (i =
/// 0; msgs.messages[i].message_p1; i++)`). Panics if the table is not
/// allocated (C dereferences NULL).
fn patterns<M: MessagePattern>(t: &Option<Vec<M>>) -> impl Iterator<Item = &M> {
    t.as_ref().expect("message table not initialised").iter().take_while(|m| m.pattern().p1.is_some())
}

// ---------------------------------------------------------------------------
// Reading the screen

/// `(Term->wid - 1) / tile_width`: the width of the message line.
fn message_line_width(game: &crate::game_view::GameView) -> i32 {
    let g = game.term();
    (g.wid - 1) / g.tile_width
}

/// Read the messages from the top of the screen (`borg_get_messages`).
///
/// Returns true when `key` holds the key to send.
pub fn borg_get_messages(st: &mut BorgState, key: &mut keypress, cursor: loc) -> bool {
    let mut borg_prompt = false;

    let mut buffer = [0u8; 1024];
    let mut t_a: u8 = 0;

    // get everything on the message line
    borg_what_text(loc { x: 0, y: 0 }, message_line_width(&st.game), &mut t_a, &mut buffer);

    // Trim whitespace
    let off = borg_trim(&mut buffer);

    // Mega-Hack -- check for possible prompts/messages
    // If the first four characters on the message line all
    // have the same attribute (or are all spaces), and they
    // are not all spaces (ascii value 0x20)...
    if t_a != COLOUR_DARK
        && (buffer[off] != b' '
            || buffer[off + 1] != b' '
            || buffer[off + 2] != b' '
            || buffer[off + 3] != b' ')
    {
        // Assume a prompt/message is available
        borg_prompt = true;
    }

    // check for strings starting "Type" because those are also prompts
    if borg_prompt && prefix(cstr(&buffer[off..]), b"Type") {
        borg_prompt = false;
    }

    // handle the messages the borg has to react to immediately
    if borg_prompt && !engine::inkey_flag() && !cstr(&buffer[off..]).is_empty() {
        let text = cstr(&buffer[off..]).to_vec();
        if let Some(code) = borg_react_prompted(st, &text, cursor) {
            key.code = code;
            return true;
        }
    }

    // Mega-Hack -- Catch "-more-" messages
    // If there is text on the first line...
    // And the game does not want a command...
    // And the cursor is on the top line...
    // And there is text before the cursor...
    // And that text is "-more-"
    if borg_prompt
        && !engine::inkey_flag()
        && cursor.y == 0
        && cursor.x >= 7
        && 0 == borg_what_text(loc { x: cursor.x - 7, y: cursor.y }, 7, &mut t_a, &mut buffer)
        && suffix(cstr(&buffer), b" -more-")
    {
        if st.cfg(BORG_VERBOSE) != 0 {
            borg_note(&st.log, "# message with -more-");
        }

        // Get the message
        if 0 == borg_what_text(loc { x: 0, y: 0 }, cursor.x - 7, &mut t_a, &mut buffer) {
            // Parse it
            let text = cstr(&buffer).to_vec();
            borg_parse(st, Some(&text));
        }
        // Clear the message
        if st.cfg(BORG_VERBOSE) != 0 {
            borg_note(&st.log, "clearing -more-");
        }
        key.code = u32::from(b' ');
        return true;
    }

    // Catch normal messages
    // If there is text on the first line...
    // And the game wants a command
    // (Patched carry 0152, official `9e4fdff`: also while the game repeats a
    // command, so a failure message reaches the parser during the repeat.)
    if borg_prompt && (engine::inkey_flag() || (!cfg!(feature = "vanilla-angband") && engine::cmd_get_nrepeats() != 0)) {
        if st.cfg(BORG_VERBOSE) != 0 {
            borg_note(&st.log, "# parse normal message");
        }
        // Get the message(s)
        if 0 == borg_what_text(loc { x: 0, y: 0 }, message_line_width(&st.game), &mut t_a, &mut buffer) {
            let mut k = cstr(&buffer).len();

            // Strip trailing spaces
            while k > 0 && buffer[k - 1] == b' ' {
                k -= 1;
            }

            // Terminate
            buffer[k] = 0;

            // Parse it
            let text = buffer[..k].to_vec();
            borg_parse(st, Some(&text));
        }

        // Clear the message (the game is asking for a command only when
        // not repeating one)
        if engine::inkey_flag() || cfg!(feature = "vanilla-angband") {
            key.code = u32::from(b' ');
            return true;
        }
    }

    false
}

// ---------------------------------------------------------------------------
// Parsing

/// Forget the known glyphs and re-add the one under the Borg, if any
/// (cheat): the common tail of "you were hit" and "the rune is broken".
fn rebuild_glyphs(st: &mut BorgState) {
    let t = &mut st.glyph.track;
    // Remove the entire array
    for i in 0..t.num.max(0) as usize {
        t.x[i] = 0;
        t.y[i] = 0;
    }
    // no known glyphs
    t.num = 0;

    // Check for glyphs under player -- Cheat.  The position may still be on
    // the previous level when this is parsed just after a level change.
    let c = st.borg.c;
    if st.game.in_bounds(c) && engine::square_iswarded(c.x, c.y) {
        let t = &mut st.glyph.track;
        t.x[t.num as usize] = c.x;
        t.y[t.num as usize] = c.y;
        t.num += 1;
    }
}

/// Delete every monster closer to the Borg than `near` (`d < near`), or
/// within `near` grids (`d <= near`), as the two loops of
/// `borg_parse_aux` do.
fn delete_kills_near(st: &mut BorgState, within: bool, near: i32) {
    // Examine all the monsters
    let mut i = 1;
    while i < i32::from(st.kills.nxt) {
        let kill = st.kills.kills[i as usize];

        // Skip dead monsters
        if kill.r_idx != crate::borg_types::RaceIdx(0) {
            // Now do distance considerations
            let x9 = kill.pos.x;
            let y9 = kill.pos.y;
            let c = st.borg.c;

            // Distance components
            let ax = if x9 > c.x { x9 - c.x } else { c.x - x9 };
            let ay = if y9 > c.y { y9 - c.y } else { c.y - y9 };

            // Distance
            let d = ax.max(ay);

            if (within && d <= near) || (!within && d < near) {
                // Kill em
                borg_flow_kill::borg_delete_kill(st, i);
            }
        }
        i += 1;
    }
}

/// A message that sets a temporary effect flag: (message prefix, the
/// flag, its new value).
type TempEffect = (&'static [u8], fn(&mut BorgTemp) -> &mut bool, bool);

/// Temporary effects, in C order.
const TEMP_EFFECTS: &[TempEffect] = &[
    // protect from evil
    (b"You feel safe from evil!", |t| &mut t.prot_from_evil, true),
    (b"You no longer feel safe from evil.", |t| &mut t.prot_from_evil, false),
    // haste self
    (b"You feel yourself moving faster!", |t| &mut t.fast, true),
    (b"You feel yourself slow down.", |t| &mut t.fast, false),
    // Bless
    (b"You feel righteous", |t| &mut t.bless, true),
    (b"The prayer has expired.", |t| &mut t.bless, false),
    // fastcast
    (b"You feel your mind accelerate.", |t| &mut t.fastcast, true),
    (b"You feel your mind slow again.", |t| &mut t.fastcast, false),
    // hero
    (b"You feel like a hero!", |t| &mut t.hero, true),
    (b"You no longer feel heroic.", |t| &mut t.hero, false),
    // berserk
    (b"You feel like a killing machine!", |t| &mut t.berserk, true),
    (b"You no longer feel berserk.", |t| &mut t.berserk, false),
];

/// The speed effects the haste carry adds (patched-borg-c 0154, official
/// Angband `2512255`), tested right after the haste pair in C. The stock
/// build does not track them.
const TEMP_SPEED_EFFECTS: &[TempEffect] = &[
    // sprint
    (b"You start sprinting.", |t| &mut t.sprint, true),
    (b"You suddenly stop sprinting.", |t| &mut t.sprint, false),
    // terror
    (b"You feel the need to run away and fast!", |t| &mut t.terror, true),
    (b"The urge to run dissipates.", |t| &mut t.terror, false),
    // stone skin
    (b"Your skin turns to stone.", |t| &mut t.stone_skin, true),
    (b"A fleshy shade returns to your skin.", |t| &mut t.stone_skin, false),
    // slow
    (b"You feel yourself moving slower!", |t| &mut t.slow, true),
    (b"You feel yourself speed up.", |t| &mut t.slow, false),
];

/// Temporary resistances and the shield, in C order.
const TEMP_RESISTS: &[TempEffect] = &[
    // resist acid
    (b"You feel resistant to acid!", |t| &mut t.res_acid, true),
    (b"You are no longer resistant to acid.", |t| &mut t.res_acid, false),
    // resist electricity
    (b"You feel resistant to electricity!", |t| &mut t.res_elec, true),
    (b"You are no longer resistant to electricity.", |t| &mut t.res_elec, false),
    // resist fire
    (b"You feel resistant to fire!", |t| &mut t.res_fire, true),
    (b"You are no longer resistant to fire.", |t| &mut t.res_fire, false),
    // resist cold
    (b"You feel resistant to cold!", |t| &mut t.res_cold, true),
    (b"You are no longer resistant to cold.", |t| &mut t.res_cold, false),
    // resist poison
    (b"You feel resistant to poison!", |t| &mut t.res_pois, true),
    (b"You are no longer resistant to poison.", |t| &mut t.res_pois, false),
    // Shield
    (b"A mystic shield forms around your body!", |t| &mut t.shield, true),
    (b"Your skin turns to stone.", |t| &mut t.shield, true),
    (b"Your mystic shield crumbles away.", |t| &mut t.shield, false),
    (b"A fleshy shade returns to your skin.", |t| &mut t.shield, false),
];

// ---------------------------------------------------------------------------
// The message tables

/// Free all messages used by the borg (`borg_free_messages`).
/// `borg_msg_len` and `borg_msg_max` are left as they are, as in C.
pub fn borg_free_messages(st: &mut BorgState) {
    let m = &mut st.msgs;
    m.buf = Vec::new();
    m.use_ = Vec::new();
    m.pos = Vec::new();
    m.num = 0;
    m.siz = 0;

    let s = &mut st.messages;
    s.suffix_pain = None;
    s.hit_by = None;
    s.spell_invis = None;
    s.spell = None;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borg_headers::borg_trait_h::BI_SPEED;
    use crate::borg_messages_react::MsgState;

    /// `MON_MSG_REPOSITORY` is list-mon-message.h.
    #[test]
    fn repository_matches_header() {
        let h = include_str!("../../angband/src/list-mon-message.h");
        let rows: Vec<&str> = h.lines().filter(|l| l.starts_with("MON_MSG(")).collect();
        assert_eq!(rows.len(), MON_MSG_REPOSITORY.len());
        for (row, (msg, kind)) in rows.iter().zip(MON_MSG_REPOSITORY.iter()) {
            let q1 = row.find('"').unwrap();
            let q2 = row.rfind('"').unwrap();
            assert_eq!(&&row.as_bytes()[q1 + 1..q2], msg, "{row}");
            let k = match *kind {
                MSG_GENERIC => "MSG_GENERIC",
                MSG_KILL => "MSG_KILL",
                MSG_FLEE => "MSG_FLEE",
                _ => unreachable!(),
            };
            assert!(row.contains(k), "{row}");
        }
        assert_eq!(MON_MSG_MAX as usize, MON_MSG_REPOSITORY.len() - 1);
    }

    #[test]
    fn parsed_pain() {
        assert_eq!(borg_get_parsed_pain(b"[is|are] hurt.", false), b" is hurt.");
        assert_eq!(borg_get_parsed_pain(b"[is|are] hurt.", true), b" are hurt.");
        // "[s]" is the singular part ("It dies.", "They die.")
        assert_eq!(borg_get_parsed_pain(b"die[s].", false), b" dies.");
        assert_eq!(borg_get_parsed_pain(b"die[s].", true), b" die.");
        // no brackets: the whole text is kept (better-borg-c milestone7
        // patch 0071; before it the last character was cut)
        let uninflected: &[u8] = if cfg!(feature = "vanilla-angband") {
            b" can move again"
        } else {
            b" can move again."
        };
        assert_eq!(borg_get_parsed_pain(b"can move again.", false), uninflected);
        assert_eq!(
            borg_get_parsed_pain(b"You hear [a|several] scream[|s] of agony!", true),
            b" You hear several screams of agony!"
        );
    }

    fn rm(p1: &[u8], p2: Option<&[u8]>, p3: Option<&[u8]>) -> ReadMessage {
        ReadMessage {
            p1: Some(p1.to_vec()),
            p2: p2.map(|s| s.to_vec()),
            p3: p3.map(|s| s.to_vec()),
        }
    }

    #[test]
    fn read_message_parts() {
        let f = borg_load_read_message;
        assert_eq!(f(b"You hear a scream."), rm(b"You hear a scream.", None, None));
        assert_eq!(f(b" lead space"), rm(b"lead space", None, None));
        assert_eq!(f(b"{name} hits you."), rm(b"hits you.", None, None));
        assert_eq!(f(b"{name} casts a spell at {target}."), rm(b"casts a spell at ", None, None));
        assert_eq!(
            f(b"{name} hits {pronoun} followers with {type} ax."),
            rm(b"hits ", Some(b"followers with "), Some(b"ax."))
        );
        assert_eq!(
            f(b"{name} hits {pronoun} followers with {type} ax and {type} breath."),
            rm(b"hits ", Some(b"followers with "), Some(b"ax and "))
        );
        // variable not at the start
        assert_eq!(f(b"Something {kind} mumbles."), rm(b"Something ", Some(b"mumbles."), None));
        // two variables in a row: empty first part
        assert_eq!(f(b"{name} {verb} at you."), rm(b"", Some(b"at you."), None));
        assert_eq!(f(b"{name} {verb} {x}."), rm(b"", None, None));
        assert_eq!(f(b"{name} {verb} {x} {y}."), rm(b"", Some(b""), None));
        // unclosed variable
        assert_eq!(f(b"{name} hits {oops"), rm(b"hits ", None, None));
    }

    /// The pain messages the game's repository gives every monster (the
    /// part of `borg_init_pain_messages` that needs no engine tables).
    fn standard_pain(st: &mut BorgState) {
        let mut list = Vec::new();
        for &(std_pain, kind) in MON_MSG_REPOSITORY.iter() {
            if kind != MSG_KILL {
                borg_messages_init::borg_insert_pain(&mut list, std_pain);
            }
        }
        st.messages.suffix_pain = Some(list);
        // The pattern tables (spells, hits) are empty here: each ends at once
        st.messages.hit_by = Some(vec![ReadMessage::default()]);
        st.messages.spell_invis = Some(vec![SpellMessage::default()]);
        st.messages.spell = Some(vec![SpellMessage::default()]);
        st.msgs = MsgState { siz: 4096, max: 256, buf: vec![0; 4096], pos: vec![0; 256], use_: vec![0; 257], ..MsgState::default() };
    }

    /// A message arrives and the next `borg_parse` call parses it.
    fn hear(st: &mut BorgState, msg: &[u8]) {
        crate::borg_messages::borg_parse(st, Some(msg));
        crate::borg_messages::borg_parse(st, None);
    }

    /// Patched carry 0154 (official Angband `2512255`, Adam Goodman, and the
    /// "You " guard on the monster pain messages, neo-angband-tracker#647):
    /// the speed trait follows the temporary effect the Borg has been told
    /// of, and the effect's end message clears it. The decision observed is
    /// the speed trait the Borg reads, through the real message parser and
    /// `borg_notice`. The game's speeds (player-calcs.c): haste, sprint and
    /// terror +10, slow -10, stone skin -5.
    #[test]
    fn speed_trait_follows_the_temporary_effect() {
        use crate::headers::list_player_timed_h::{TMD_FAST, TMD_SLOW, TMD_SPRINT, TMD_STONESKIN, TMD_TERROR};
        // (effect, the message that ends it)
        let cases: [(Option<usize>, &[u8]); 6] = [
            (None, b"You feel yourself slow down."),
            (Some(TMD_FAST as usize), b"You feel yourself slow down."),
            (Some(TMD_SPRINT as usize), b"You suddenly stop sprinting."),
            (Some(TMD_TERROR as usize), b"The urge to run dissipates."),
            (Some(TMD_SLOW as usize), b"You feel yourself speed up."),
            (Some(TMD_STONESKIN as usize), b"A fleshy shade returns to your skin."),
        ];
        // Each case's (speed while the effect lasts, speed after its end
        // message, a haste/slow flag left set), in the order above.
        let mut seen = Vec::new();
        for (effect, end) in cases {
            let mut st = crate::test_state::warrior_in_a_room_with(|v| {
                if let Some(t) = effect {
                    v.timed[t] = 10;
                }
            });
            standard_pain(&mut st);
            crate::borg_trait::borg_notice(&mut st, true);
            let during = st.borg.tr(BI_SPEED);

            // The effect ends: the game clears it (a Borg whose game has no
            // effect, holding what the Borg was told) and says so
            let told = st.borg.temp;
            let mut st = crate::test_state::warrior_in_a_room();
            standard_pain(&mut st);
            st.borg.temp = told;
            hear(&mut st, end);
            crate::borg_trait::borg_notice(&mut st, true);
            let t = st.borg.temp;
            let stale = t.fast || t.sprint || t.terror || t.slow || t.stone_skin;
            seen.push((during, st.borg.tr(BI_SPEED), stale));
        }
        // The carried Borg: the game's speed, 110 after, nothing stale.
        // The stock Borg reads the game's timed values, so haste and sprint
        // are right while they last and terror is half (115) and slow and
        // stone skin nothing; after the end the speed is right (the game's
        // value is gone) but the flag of a haste, sprint or terror stays set:
        // haste's own end message is taken for a monster's pain and the
        // other two have no end message handler.
        let want = if cfg!(feature = "vanilla-angband") {
            vec![(110, 110, false), (120, 110, true), (120, 110, true), (115, 110, true), (110, 110, false), (110, 110, false)]
        } else {
            vec![(110, 110, false), (120, 110, false), (120, 110, false), (120, 110, false), (100, 110, false), (105, 110, false)]
        };
        assert_eq!(seen, want);
    }

    /// "You feel yourself slow down." is the player's, not a monster's pain:
    /// the carried parser does not queue it as one, the stock parser does.
    #[test]
    fn a_you_message_is_not_a_monsters_pain() {
        let mut st = crate::test_state::warrior_in_a_room();
        standard_pain(&mut st);
        for msg in [&b"You feel yourself slow down."[..], b"You feel yourself speed up."] {
            standard_pain(&mut st);
            hear(&mut st, msg);
            assert_eq!(st.msgs.num != 0, cfg!(feature = "vanilla-angband"), "{}", String::from_utf8_lossy(msg));
        }
        standard_pain(&mut st);
        hear(&mut st, b"The cave bear wails out in pain!");
        assert_eq!(st.msgs.num, 1);
        let reaction = if cfg!(feature = "vanilla-angband") {
            &b"QUAKE:Somebody\0"[..]
        } else {
            &b"PAIN:The cave bear\0"[..]
        };
        assert!(st.msgs.buf.starts_with(reaction));
    }

    #[test]
    fn strnfmt_like_c() {
        let mut b = [0xffu8; 8];
        assert_eq!(strnfmt_s(&mut b, 4, b"abcdef"), 3);
        assert_eq!(&b[..4], b"abc\0");
        assert_eq!(strnfmt_s(&mut b, 1, b"abc"), 0);
        assert_eq!(b[0], 0);
        // max 0: no limit
        assert_eq!(strnfmt_s(&mut b, 0, b"abc"), 3);
        assert_eq!(&b[..4], b"abc\0");
        assert_eq!(tagged(b"HIT:", &[b'x'; 300]).len(), 255);
    }
}

// The parts of this module (Track O2, O14).
mod borg_messages_parse;
#[allow(unused_imports)]
pub use borg_messages_parse::*;
mod borg_messages_init;
#[allow(unused_imports)]
pub use borg_messages_init::*;
