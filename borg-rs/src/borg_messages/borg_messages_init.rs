//! The message tables the Borg reads: spells, pain, hits, loaded at start-up.
//!
//! Moved from `borg_messages.rs` (Track O2, O14), no body changed.

use super::*;

/// All parts equal or the same nullness (`borg_read_message_equal`).
pub(super) fn borg_read_message_equal(a: &ReadMessage, b: &ReadMessage) -> bool {
    a.p1 == b.p1 && a.p2 == b.p2 && a.p3 == b.p3
}

/// Add a pattern to a table unless an equal one is there (`insert_msg`);
/// `None` adds the NULL end.
pub(super) fn insert_msg<M: MessagePattern>(msgs: &mut Option<Vec<M>>, msg: Option<M>) {
    // this way we don't have to pre-create the array
    let v = msgs.get_or_insert_with(Vec::new);

    let Some(msg) = msg else {
        // NULL end (the C array is shrunk to fit here)
        v.push(M::default());
        return;
    };

    if !v.iter().any(|m| borg_read_message_equal(m.pattern(), msg.pattern())) {
        v.push(msg);
    }
}

/// `borg_trim_lead_space`: drop one leading space.
pub(super) fn borg_trim_lead_space(s: &[u8]) -> &[u8] {
    s.strip_prefix(b" ").unwrap_or(s)
}

/// `format("%.*s", n, s)`: at most `n` bytes (and at most 1023).
pub(super) fn first_bytes(s: &[u8], n: usize) -> &[u8] {
    let s = fmt_arg(s);
    &s[..n.min(s.len())]
}

/// Skip leading spaces (`while (suffix[0] == ' ') suffix++;`).
pub(super) fn skip_spaces(s: &[u8]) -> &[u8] {
    let n = s.iter().take_while(|&&c| c == b' ').count();
    &s[n..]
}

/// The offset of the first `c` in `s` (`strchr`).
pub(super) fn strchr(s: &[u8], c: u8) -> Option<usize> {
    s.iter().position(|&x| x == c)
}

/// Break a string into a pattern (`borg_load_read_message`).
///
/// a message can have up to three parts broken up by variables
/// ex: "{name} hits {pronoun} followers with {type} ax."
/// " hits ", " followers with ", " ax."
/// if the message has more parts than that, they are ignored so
/// ex: "{name} hits {pronoun} followers with {type} ax and {type} breath."
/// would end up as
/// " hits ", " followers with ", " ax and "
/// hopefully this is enough to keep the messages as unique as possible
pub(super) fn borg_load_read_message(message: &[u8]) -> ReadMessage {
    let mut r = ReadMessage::default();

    let Some(close) = strchr(message, b'}') else {
        // no variables, use message as is
        r.p1 = Some(borg_trim_lead_space(message).to_vec());
        return r;
    };
    // skip leading variable, if there is one
    let mut suffix: &[u8] = if message[0] == b'{' { &message[close + 1..] } else { message };
    let Some(var) = strchr(suffix, b'{') else {
        // one variable, use message post variable
        r.p1 = Some(borg_trim_lead_space(suffix).to_vec());
        return r;
    };
    // `var` as a slice (`strchr` result)
    let mut var: &[u8] = &suffix[var..];
    suffix = skip_spaces(suffix);
    let part_len = suffix.len() - var.len();
    r.p1 = Some(first_bytes(suffix, part_len).to_vec());
    let Some(close) = strchr(var, b'}') else {
        return r; // this should never happen but ... if a string is { with no }
    };
    suffix = &var[close + 1..];
    let Some(v) = strchr(suffix, b'{') else {
        suffix = skip_spaces(suffix);

        // two variables, ignore if last part is just .
        if !suffix.is_empty() && !streq(suffix, b".") {
            r.p2 = Some(suffix.to_vec());
        }
        return r;
    };
    var = &suffix[v..];
    suffix = skip_spaces(suffix);
    let part_len = suffix.len() - var.len();
    if part_len != 0 {
        r.p2 = Some(borg_trim_lead_space(first_bytes(suffix, part_len)).to_vec());
    }
    let Some(close) = strchr(var, b'}') else {
        return r; // this should never happen but ... if a string is { with no }
    };
    suffix = &var[close + 1..];
    let Some(v) = strchr(suffix, b'{') else {
        suffix = skip_spaces(suffix);
        // three variables, ignore if last part is just .
        if !suffix.is_empty() && !streq(suffix, b".") {
            let part = Some(borg_trim_lead_space(suffix).to_vec());
            if r.p2.is_some() {
                r.p3 = part;
            } else {
                r.p2 = part;
            }
        }
        return r;
    };
    var = &suffix[v..];
    suffix = skip_spaces(suffix);
    let part_len = suffix.len() - var.len();
    let part = Some(borg_trim_lead_space(first_bytes(suffix, part_len)).to_vec());
    if r.p2.is_some() {
        r.p3 = part;
    } else {
        r.p2 = part;
    }

    r
}

/// Load the monster spell messages (`borg_init_spell_messages`).
pub(super) fn borg_init_spell_messages(st: &mut BorgState) {
    for (index, levels) in engine::monster_spell_texts() {
        let spell = crate::borg_types::MonSpellIdx(index);
        let entry = |m: &[u8]| Some(SpellMessage { pattern: borg_load_read_message(m), spell });
        for level in levels {
            if let Some(m) = &level.blind_message {
                insert_msg(&mut st.messages.spell_invis, entry(m));
            }
            if let Some(m) = &level.message {
                insert_msg(&mut st.messages.spell, entry(m));
            }
            if let Some(m) = &level.miss_message {
                insert_msg(&mut st.messages.spell, entry(m));
            }
        }
    }
    // null terminate
    insert_msg(&mut st.messages.spell_invis, None);
    insert_msg(&mut st.messages.spell, None);
}

/// A pain message with its `[singular|plural]` parts resolved, after a
/// leading space (`borg_get_parsed_pain`; HACK pluralize code stolen from
/// mon-msg.c).
///
/// As in C, the buffer has room for the leading space, the text and the
/// terminator (`strlen(pain) + 2`), so the last character is kept
/// (better-borg-c milestone7 patch 0071).
pub(super) fn borg_get_parsed_pain(pain: &[u8], do_plural: bool) -> Vec<u8> {
    #[derive(PartialEq)]
    enum Parse {
        Normal,
        Single,
        Plural,
    }
    // Room for the leading space, the text and the terminator
    let buflen = pain.len() + if cfg!(feature = "vanilla-angband") { 1 } else { 2 };
    let mut buf = vec![b' '];
    let mut state = Parse::Normal;

    // for the borg, always start with a space
    for &cur in pain {
        if buf.len() >= buflen - 1 {
            break;
        }
        // The characters '[|]' switch parsing mode and are never output.
        // The syntax is [singular|plural]
        if state == Parse::Normal && cur == b'[' {
            state = Parse::Single;
        } else if state == Parse::Single && cur == b'|' {
            state = Parse::Plural;
        } else if state != Parse::Normal && cur == b']' {
            state = Parse::Normal;
        } else if state == Parse::Normal
            || (state == Parse::Single && !do_plural)
            || (state == Parse::Plural && do_plural)
        {
            // Copy the characters according to the mode
            buf.push(cur);
        }
    }
    buf
}

/// Add the singular and plural forms of a pain message
/// (`borg_insert_pain`).
pub(super) fn borg_insert_pain(list: &mut Vec<Vec<u8>>, pain: &[u8]) {
    list.push(borg_get_parsed_pain(pain, false));
    list.push(borg_get_parsed_pain(pain, true));
}

/// Load the monster pain messages (`borg_init_pain_messages`).
pub(super) fn borg_init_pain_messages(st: &mut BorgState) {
    let mut list = Vec::new();

    for idx in 0..usize::from(crate::knowledge::z_info().mp_max) {
        for m in engine::pain_texts(idx) {
            let Some(m) = m else { break };
            borg_insert_pain(&mut list, &m);
        }
    }

    // some more standard messages
    for (idx, &(std_pain, kind)) in MON_MSG_REPOSITORY.iter().enumerate().take(MON_MSG_MAX as usize) {
        if kind == MSG_KILL {
            continue;
        }

        let idx = idx as u32;
        if [
            MON_MSG_DISAPPEAR,
            MON_MSG_95,
            MON_MSG_75,
            MON_MSG_50,
            MON_MSG_35,
            MON_MSG_20,
            MON_MSG_10,
            MON_MSG_0,
        ]
        .contains(&idx)
        {
            continue;
        }
        borg_insert_pain(&mut list, std_pain);
    }

    st.messages.suffix_pain = Some(list);
}

/// Load the "player hit by" messages (`borg_init_hit_by_messages`).
pub(super) fn borg_init_hit_by_messages(st: &mut BorgState) {
    // the donor also stores each blow's message type, which nothing reads
    // (#510)
    for (_msgt, messages) in engine::blow_method_texts() {
        for m in messages.iter().flatten() {
            insert_msg(&mut st.messages.hit_by, Some(borg_load_read_message(m)));
        }
    }
    // null terminate
    insert_msg(&mut st.messages.hit_by, None);
}

/// Init all messages used by the borg (`borg_init_messages`).
pub fn borg_init_messages(st: &mut BorgState) {
    borg_free_messages(st);

    borg_init_spell_messages(st);
    borg_init_pain_messages(st);
    borg_init_hit_by_messages(st);

    // Message tracking
    let m = &mut st.msgs;

    // No chars saved yet
    m.len = 0;

    // Maximum buffer size
    m.siz = 4096;

    // Allocate a buffer
    m.buf = vec![0; m.siz as usize];

    // No msg's saved yet
    m.num = 0;

    // Maximum number of messages
    m.max = 256;

    // Allocate array of positions
    m.pos = vec![0; m.max as usize];

    // Allocate array of use-types
    m.use_ = vec![0; m.max as usize];
}
