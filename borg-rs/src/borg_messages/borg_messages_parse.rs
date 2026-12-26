//! Parsing the game's messages into the Borg's records (`borg_parse`).
//!
//! Moved from `borg_messages.rs` (Track O2, O14), no body changed.

use crate::headers::z_type_h::loc;
use super::*;

/// Set the flag of the first entry whose text starts `msg`; returns
/// whether one matched.
pub(super) fn set_temp(st: &mut BorgState, msg: &[u8], effects: &[TempEffect]) -> bool {
    for (text, flag, v) in effects {
        if prefix(msg, text) {
            *flag(&mut st.borg.temp) = *v;
            return true;
        }
    }
    false
}

/// `INVEN_WIELD` (`z_info->pack_size`)
pub(super) fn inven_wield() -> usize {
    usize::from(crate::knowledge::z_info().pack_size)
}

/// Parse one message (`borg_parse_aux`).
///
/// `msg` is the text, `len` its length as C passes it.
///
/// Note that detecting "death" is EXTREMELY important, to prevent
/// all sorts of errors arising from attempting to parse the "tomb"
/// screen, and to allow the user to "observe" the "cause" of death.
///
/// Note that detecting "failure" is EXTREMELY important, to prevent
/// bizarre situations after failing to use a staff of perceptions,
/// which would otherwise go ahead and send the "item index" which
/// might be a legal command (such as "a" for "aim").  This method
/// is necessary because the Borg cannot parse "prompts", and must
/// assume the success of the prompt-inducing command, unless told
/// otherwise by a failure message.  Also, we need to detect failure
/// because some commands, such as detection spells, need to induce
/// further processing if they succeed, but messages are only given
/// if the command fails.
///
/// Note that certain other messages may contain useful information,
/// and so they are "analyzed" and sent to "borg_react()", which just
/// queues the messages for later analysis in the proper context.
///
/// Along with the actual message, we send a special formatted buffer,
/// containing a leading "opcode", which may contain extra information,
/// such as the index of a spell, and an "argument" (for example, the
/// capitalized name of a monster), with a "colon" to separate them.
///
/// We notice a few "terrain feature" messages here so we can acquire
/// knowledge about wall types and door types.
pub(super) fn borg_parse_aux(st: &mut BorgState, msg: &[u8], len: i32) {
    // `ag` (`&borg_grids[borg.goal.g.y][borg.goal.g.x]`), read at each use
    let g = st.borg.goal.g;
    let ag_feat = |st: &BorgState| i32::from(st.cave.grid(g).feat);
    let set_ag_feat = |st: &mut BorgState, f: u32| st.cave.grid_mut(g).feat = f as u8;

    // "who" after a prefix of `tmp` bytes:
    // `strnfmt(who, 1 + len - (tmp + 1), "%s", msg + tmp)`
    let who_after = |tmp: usize| who_text(size_of_int(1 + len - (tmp as i32 + 1)), &msg[tmp..]);

    // Log (if needed)
    if st.cfg(BORG_VERBOSE) != 0 {
        let mut note = b"# Parse Msg bite <".to_vec();
        note.extend_from_slice(fmt_arg(msg));
        note.push(b'>');
        borg_note_bytes(&st.log, &note);
    }

    // Notice death
    if prefix(msg, b"You die.") {
        // Abort (unless cheating)
        if !(engine::player_wizard()
            || st.game.opt(OPT_cheat_live)
            || st.borg.status.cheat_death)
        {
            // Abort
            crate::borg_think::borg_oops(st, "death");

            // Abort right now if not reincarnating
            if st.borg.status.respawning == 0 {
                st.borg.status.active = false;
            }
            // Noise XXX XXX XXX
            engine::term_xtra(engine::TERM_XTRA_NOISE, 1);
        }

        // Done
        return;
    }

    // Notice "failure"
    if prefix(msg, b"You failed ") {
        // Store the keypress
        borg_note(&st.log, "# Normal failure.");

        // Set the failure flag
        st.update.failure = true;

        // Flush our key-buffer
        borg_flush(st);

        // If we were casting a targetted spell and failed
        // it does not mean we can't target that location
        st.fight_attack.successful_target = 0;

        // In case we failed our emergency use of MM
        st.io.confirm_target = false;

        // In case it was a Resistance refresh
        if st.fight_defend.attempting_refresh_resist {
            if st.borg.resistance > 1 {
                st.borg.resistance = (i32::from(st.borg.resistance) - 25000) as i16;
            }
            st.fight_defend.attempting_refresh_resist = false;
        }

        return;
    }

    // Mega-Hack -- Check against the search string
    if st.messages.match_[0] != 0 && strstr(msg, cstr(&st.messages.match_)).is_some() {
        // Clean cancel
        st.borg.status.cancel = true;
    }

    // Ignore teleport trap
    if prefix(msg, b"You hit a teleport") {
        return;
    }

    // Ignore arrow traps
    if prefix(msg, b"An arrow ") {
        return;
    }

    // Ignore dart traps
    if prefix(msg, b"A small dart ") {
        return;
    }

    // Ignore canceled repeat messages (0152, official `9e4fdff`)
    if !cfg!(feature = "vanilla-angband") && prefix(msg, b"Cancelled") {
        // canceling clears old failures
        st.update.failure = false;
        return;
    }

    let quake = if cfg!(feature = "vanilla-angband") {
        prefix(msg, b"The cave ")
    } else {
        prefix(msg, b"The cave ceiling ")
            || prefix(msg, b"The cave floor ")
            || prefix(msg, b"The cave quakes")
    };
    if quake {
        borg_react(st, msg, b"QUAKE:Somebody");
        st.glyph.needs_new_sea = true;
        return;
    }

    if prefix(msg, b"You are too afraid to attack ") {
        let who = who_after(b"You are too afraid to attack ".len());
        borg_react(st, msg, &tagged(b"AFRAID:", &who));
        return;
    }

    // amnesia attacks, re-id wands, staves, equipment.
    // (0152, official `9e4fdff`: each of these now ends the parse; the
    // stock Borg fell through to the later tests.)
    let ends = !cfg!(feature = "vanilla-angband");
    if prefix(msg, b"You feel your memories fade.") {
        // Set the borg flag
        st.borg.trait_[BI_ISFORGET as usize] = 1;
        if ends {
            return;
        }
    }
    if streq(msg, b"Your memories come flooding back.") {
        st.borg.trait_[BI_ISFORGET as usize] = 0;
        if ends {
            return;
        }
    }

    if streq(msg, b"You have been knocked out.") {
        borg_note(&st.log, "Ignoring Messages While KO'd");
        st.borg.dont_react = true;
        if ends {
            return;
        }
    }
    if streq(msg, b"You are paralyzed") {
        borg_note(&st.log, "Ignoring Messages While Paralyzed");
        st.borg.dont_react = true;
        if ends {
            return;
        }
    }

    // Hallucination -- Open
    if streq(msg, b"You feel drugged!") {
        borg_note(&st.log, "# Hallucinating.  Special control of wanks.");
        st.borg.trait_[BI_ISIMAGE as usize] = 1;
        if ends {
            return;
        }
    }

    if streq(msg, b"The draining fails.") {
        borg_react(st, msg, b"MISS_BY:something");
        return;
    }

    // Hallucination -- Close
    if streq(msg, b"You can see clearly again.") {
        borg_note(&st.log, "# Hallucination ended.  Normal control of wanks.");
        st.borg.trait_[BI_ISIMAGE as usize] = 0;
    }

    // Hit somebody
    if prefix(msg, b"You hit ") {
        let who = who_after(b"You hit ".len());
        borg_react(st, msg, &tagged(b"HIT:", &who));
        return;
    }
    if prefix(msg, b"You bite ") {
        let who = who_after(b"You bite ".len());
        borg_react(st, msg, &tagged(b"HIT:", &who));
        st.fight_attack.target_closest = 1;
        return;
    }
    if prefix(msg, b"You draw power from") {
        st.fight_attack.target_closest = 1;
        return;
    }
    if prefix(msg, b"No Available Target.") {
        st.fight_attack.target_closest = -12;
        return;
    }
    if prefix(msg, b"This spell must target a monster.") {
        st.fight_attack.target_closest = -12;
        return;
    }
    if prefix(msg, b"Not enough room next to ") {
        st.fight_attack.target_closest = -12;
        return;
    }

    // Miss somebody
    if prefix(msg, b"You miss ") {
        let who = who_after(b"You miss ".len());
        borg_react(st, msg, &tagged(b"MISS:", &who));
        return;
    }

    // Miss somebody (because of fear): never reached, the same prefix
    // returned above
    if prefix(msg, b"You are too afraid to attack ") {
        let who = who_after(b"You are too afraid to attack ".len());
        borg_react(st, msg, &tagged(b"MISS:", &who));
        return;
    }

    // "Your <equipment> is unaffected!"
    // Note that this check must be before the suffix_pain
    // because suffix_pain will look for 'is unaffected!' and
    // assume it is talking about a monster which in turn will
    // yield to the Player Ghost being created.
    if prefix(msg, b"Your ") {
        if suffix(msg, b" is unaffected!") {
            // Your equipment ignored the attack.
            // Ignore the message
            return;
        }
    } else if parse_monster_message(st, msg, len) {
        return;
    }

    // Feature XXX XXX XXX
    if streq(msg, b"The door appears to be broken.") {
        // Only process open doors
        if ag_feat(st) == FEAT_OPEN as i32 {
            // Mark as broken
            set_ag_feat(st, FEAT_BROKEN);

            // Clear goals
            st.borg.goal.forget();
        }
        return;
    }

    // Feature XXX XXX XXX
    if streq(msg, b"This seems to be permanent rock.") {
        // Only process walls
        if ag_feat(st) >= FEAT_GRANITE as i32 && ag_feat(st) <= FEAT_PERM as i32 {
            // Mark the wall as permanent
            set_ag_feat(st, FEAT_PERM);

            // Clear goals
            st.borg.goal.forget();
        }

        return;
    }

    // Feature XXX XXX XXX
    if streq(msg, b"You tunnel into the granite wall.") {
        // reseting my anti-bounce count
        st.borg.antibounce_count = 1;

        // Only process walls
        if ag_feat(st) >= FEAT_GRANITE as i32 && ag_feat(st) <= FEAT_PERM as i32 {
            // Mark the wall as granite
            set_ag_feat(st, FEAT_GRANITE);

            // Clear goals
            st.borg.goal.forget();
        }

        return;
    }

    // Feature XXX XXX XXX
    if streq(msg, b"You tunnel into the quartz vein.") {
        if ag_feat(st) == FEAT_MAGMA_K as i32 {
            // Process magma veins with treasure
            set_ag_feat(st, FEAT_QUARTZ_K);
            st.borg.goal.forget();
        } else if ag_feat(st) == FEAT_MAGMA as i32 {
            // Process magma veins
            set_ag_feat(st, FEAT_QUARTZ);
            st.borg.goal.forget();
        }

        return;
    }

    // Feature XXX XXX XXX
    if streq(msg, b"You tunnel into the magma vein.") {
        if ag_feat(st) == FEAT_QUARTZ_K as i32 {
            // Process quartz veins with treasure
            set_ag_feat(st, FEAT_MAGMA_K);
            st.borg.goal.forget();
        } else if ag_feat(st) == FEAT_QUARTZ as i32 {
            // Process quartz veins
            set_ag_feat(st, FEAT_MAGMA);
            st.borg.goal.forget();
        }

        return;
    }

    // check for trying to dig when you can't
    if prefix(msg, b"You chip away futilely ") {
        // get rid of the goal monster we were chasing
        if i32::from(st.borg.goal.type_0) == GOAL_KILL {
            let k = st.cave.grid(g).kill;
            if k != 0 {
                borg_flow_kill::borg_delete_kill(st, i32::from(k));
            }
        }
        return;
    }

    // Word of Recall -- Ignition
    if prefix(msg, b"The air about you becomes ") {
        // Initiate recall
        // Guess how long it will take to lift off
        // Guess. game turns x 1000 ( 15+rand(20))
        st.borg.goal.recall_in(15000 + 5000);
        return;
    }

    // Deep Descent -- Ignition
    if prefix(msg, b"The air around you starts ") {
        // Initiate descent
        // Guess. game turns x 1000 ( 3+rand(4))
        st.borg.goal.descend_in(3000 + 2000);
        return;
    }

    // Word of Recall -- Lift off
    if prefix(msg, b"You feel yourself yanked ") {
        // Flush our key-buffer
        // this is done in case the borg had been aiming a
        // shot before recall hit
        borg_flush(st);

        // Recall complete
        st.borg.goal.recall_in(0);
        return;
    }

    // Deep Descent  -- Lift off
    if prefix(msg, b"The floor opens beneath you!") {
        // Flush our key-buffer
        borg_flush(st);

        // Recall complete
        st.borg.goal.descend_in(0);
        return;
    }

    // Word of Recall -- Cancelled
    if prefix(msg, b"A tension leaves ") {
        st.borg.goal.recall_in(0);
        return;
    }

    // Deep Descent -- Cancelled (only happens on death)
    if prefix(msg, b"The air around you stops ") {
        st.borg.goal.descend_in(0);
        return;
    }

    // Wearing Cursed Item
    if prefix(msg, b"Oops!  It feels deathly cold!") {
        // this should only happen with STICKY items, The Crown of Morgoth
        // or The One Ring
        return;
    }

    // Temporary effects (each test returns when it matches)
    if set_temp(st, msg, TEMP_EFFECTS) {
        return;
    }
    if !cfg!(feature = "vanilla-angband") && set_temp(st, msg, TEMP_SPEED_EFFECTS) {
        return;
    }

    // Sense Invisible
    if prefix(msg, b"Your eyes feel very sensitive!") {
        st.borg.see_inv = 30000;
        return;
    }
    if prefix(msg, b"Your eyes no longer feel so sensitive.") {
        st.borg.see_inv = 0;
        return;
    }

    // check for wall blocking but not when confused
    if prefix(msg, b"There is a wall ") && st.borg.tr(BI_ISCONFUSED) == 0 {
        st.borg.status.redraw = true;
        st.borg.status.need_alter = true;
        st.borg.goal.forget();
        return;
    }

    // check for closed door but not when confused
    if prefix(msg, b"There is a closed door blocking your way.")
        && st.borg.tr(BI_ISCONFUSED) == 0
        && st.borg.tr(BI_ISIMAGE) == 0
    {
        st.borg.status.redraw = true;
        st.borg.status.need_alter = true;
        st.borg.goal.forget();
        return;
    }

    // check for mis-alter command.  Sometime induced by never_move guys
    if prefix(msg, b"You spin around.") && st.borg.tr(BI_ISCONFUSED) == 0 {
        // if the guy is too close then delete him.
        delete_kills_near(st, false, 4);

        st.borg.status.no_alter = true;
        st.borg.goal.forget();
        return;
    }

    // Check for the missing staircase
    if prefix(msg, b"No known path to ") || prefix(msg, b"Something is here.") {
        // make sure the borg does not think he's on one
        // Remove all stairs from the array.
        st.stairs.less.num = 0;
        st.stairs.more.num = 0;
        let c = st.borg.c;
        st.cave.grid_mut(c).feat = FEAT_BROKEN as u8;

        return;
    }

    // Feature XXX XXX XXX
    if prefix(msg, b"You see nothing there ") {
        set_ag_feat(st, FEAT_BROKEN);

        st.borg.status.no_alter = true;
        // Clear goals
        st.borg.goal.forget();
        return;
    }

    // Hack to protect against clock overflows and errors
    if prefix(msg, b"Illegal ") {
        borg_execute(&st.cmds, Command::Escape);
        borg_execute(&st.cmds, Command::Escape);
        st.borg.antibounce_count = (i32::from(st.borg.antibounce_count) + 100) as i16;
        return;
    }

    // Hack to protect against clock overflows and errors
    if prefix(msg, b"You have nothing to identify") {
        borg_execute(&st.cmds, Command::Escape);
        borg_execute(&st.cmds, Command::Escape);
        st.borg.antibounce_count = (i32::from(st.borg.antibounce_count) + 100) as i16;

        // ID all items (equipment, INVEN_WIELD ..= INVEN_FEET)
        for item in &mut st.items.items[inven_wield()..=inven_wield() + 11] {
            if item.iqty != 0 {
                item.ident = true;
            }
        }

        // ID all items (inventory; up to and including INVEN_WIELD)
        for item in &mut st.items.items[..=inven_wield()] {
            if item.iqty != 0 {
                item.ident = true;
            }
        }
        return;
    }

    // Hack to protect against clock overflows and errors (no return: the
    // tests below run too)
    if prefix(msg, b"Identifying The Phial") {
        // ID item (equipment, INVEN_LIGHT)
        st.items.items[inven_wield() + 5].ident = true;

        borg_execute(&st.cmds, Command::Escape);
        borg_execute(&st.cmds, Command::Escape);
        st.borg.antibounce_count = (i32::from(st.borg.antibounce_count) + 100) as i16;
    }

    // Temporary resistances and the shield (each test returns when it
    // matches)
    if set_temp(st, msg, TEMP_RESISTS) {
        return;
    }

    // Glyph of Warding (the spell no longer gives a report)
    // Sadly  Rune of Protection has no message
    if prefix(msg, b"You inscribe a mystic symbol on the ground!") {
        let c = st.borg.c;
        let t = &st.glyph.track;
        // Check for an existing glyph
        let mut i: i32 = 0;
        while i < i32::from(t.num) {
            // Stop if we already new about this glyph
            if t.x[i as usize] == c.x && t.y[i as usize] == c.y {
                break;
            }
            i += 1;
        }

        // Track the newly discovered glyph
        if i == i32::from(t.num) && i < i32::from(t.size) {
            borg_note(&st.log, "# Noting the creation of a glyph.");
            let t = &mut st.glyph.track;
            t.x[i as usize] = c.x;
            t.y[i as usize] = c.y;
            t.num += 1;
        }

        return;
    }
    if prefix(msg, b"The rune of protection is broken!") {
        // we won't know which is broken so erase them all and
        // allow the borg to scan the screen and rebuild the array.
        // He won't see the one under him though.  So a special check
        // must be made.
        rebuild_glyphs(st);
        return;
    }
    // failed glyph spell message
    if prefix(msg, b"The object resists the spell") || prefix(msg, b"There is no clear floor") {
        // Forget the newly created-though-failed glyph.  Nothing was
        // tracked if the list is already empty, and clearing the
        // actually-tracked entry keeps the write inside the array.
        let t = &mut st.glyph.track;
        if t.num > 0 {
            t.num -= 1;
            t.x[t.num as usize] = 0;
            t.y[t.num as usize] = 0;
        }

        // note it
        borg_note(&st.log, "# Removing the Glyph under me, placing with broken door.");

        // mark that we are not on a clear spot.  The borg ignores
        // broken doors and this will keep him from casting it again.
        set_ag_feat(st, FEAT_BROKEN);
        return;
    }

    // In the dark, clear remembered rubble around the borg.
    if prefix(msg, b"You have removed the ") {
        if cfg!(feature = "vanilla-angband") {
            // The stock Borg's loop runs once and tests the goal grid
            // (`ag`), not the grids around it (0142, #502)
            if st.borg.tr(BI_LIGHT) == 0 && ag_feat(st) == FEAT_RUBBLE as i32 {
                set_ag_feat(st, FEAT_BROKEN);
            }
        } else if st.borg.tr(BI_LIGHT) == 0 {
            let c = st.borg.c;
            for y in c.y - 1..=c.y + 1 {
                for x in c.x - 1..=c.x + 1 {
                    if st.game.in_bounds(loc { x: x, y: y }) {
                        let grid = st.cave.grid_mut(loc { x: x, y: y });
                        if grid.feat == FEAT_RUBBLE as u8 {
                            grid.feat = FEAT_BROKEN as u8;
                        }
                    }
                }
            }
        }
        return;
    }

    if prefix(msg, b"The enchantment failed") {
        // reset our anti-bounce count for this
        st.borg.antibounce_count = 1;
        return;
    }

    // need to kill monsters when WoD is used
    if prefix(msg, b"There is a searing blast of light!") {
        // Examine all the monsters (within 12 grids)
        delete_kills_near(st, true, 12);

        // Remove the region fear as well
        let c = st.borg.c;
        st.danger.fear_region[(c.y / 11) as usize][(c.x / 11) as usize] = 0;

        return;
    }

    // Be aware and concerned of busted doors
    if prefix(msg, b"You hear a door burst open!") {
        // on level 1 and 2 be concerned.  Could be Grip or Fang
        if st.borg.tr(BI_CDEPTH) <= 3 && st.borg.tr(BI_CLEVEL) <= 5 {
            st.borg.mon.scary = true;
        }
    }

    // Some spells move the borg from his grid
    if prefix(msg, b"commands you to return.")
        || prefix(msg, b"teleports you away.")
        || prefix(msg, b"gestures at your feet.")
    {
        // The lunal mode is removed (borg-rs#60). The note is kept because
        // it is in the C oracle's message log for every such spell, and the
        // default-config parity compares messages.log byte for byte.
        borg_note(&st.log, "# Disconnecting Lunal Mode due to monster spell.");
    }

    // Feelings about the level
    for (i, text) in PREFIX_FEELING_DANGER.iter().enumerate() {
        // "You feel..." (etc)
        if prefix(msg, text) {
            borg_react(st, msg, format!("FEELING_DANGER:{}", i).as_bytes());
            return;
        }
    }

    for (i, text) in SUFFIX_FEELING_STUFF.iter().enumerate() {
        // "You feel..." (etc)
        if suffix(msg, text) {
            borg_react(st, msg, format!("FEELING_STUFF:{}", i).as_bytes());
            return;
        }
    }
}

/// The monster messages of `borg_parse_aux` (pain, kills, deaths, blinks,
/// misses, hits, spells, states), for messages that do not start with
/// "Your ". Returns true where C returns.
pub(super) fn parse_monster_message(st: &mut BorgState, msg: &[u8], len: i32) -> bool {
    // "who" before a suffix of `tmp` bytes: `strnfmt(who, 1 + len - tmp, "%s", msg)`
    let who_before = |tmp: usize| who_text(size_of_int(1 + len - tmp as i32), msg);
    // "who" after a prefix of `tmp` bytes:
    // `strnfmt(who, 1 + len - (tmp + 1), "%s", msg + tmp)`
    let who_after = |tmp: usize| who_text(size_of_int(1 + len - (tmp as i32 + 1)), &msg[tmp..]);

    // "It screams in pain." (etc)
    // A monster's pain message names the monster, never the player, so a
    // "You ..." message ("You feel yourself slow down.") is not one: left
    // to this test it never reaches the timed effects (patched-borg-c
    // 0154, neo-angband-tracker#647).
    let pain = st.messages.suffix_pain.as_ref().expect("pain messages not initialised");
    let not_you = cfg!(feature = "vanilla-angband") || !prefix(msg, b"You ");
    if let Some(p) = pain.iter().filter(|_| not_you).find(|p| suffix(msg, p)) {
        let who = who_before(p.len());
        borg_react(st, msg, &tagged(b"PAIN:", &who));
        return true;
    }

    // "You have killed it." (etc)
    for p in PREFIX_KILL {
        if prefix(msg, p) {
            let who = who_after(p.len());
            borg_react(st, msg, &tagged(b"KILL:", &who));
            return true;
        }
    }

    // "It dies." (etc)
    for s in SUFFIX_DIED {
        if suffix(msg, s) {
            let who = who_before(s.len());
            borg_react(st, msg, &tagged(b"DIED:", &who));
            return true;
        }
    }

    // "It blinks or telports." (etc)
    for s in SUFFIX_BLINK {
        if suffix(msg, s) {
            let who = who_before(s.len());
            borg_react(st, msg, &tagged(b"BLINK:", &who));
            return true;
        }
    }

    // "It misses you."
    if suffix(msg, b" misses you.") {
        let who = who_before(b" misses you.".len());
        borg_react(st, msg, &tagged(b"MISS_BY:", &who));
        return true;
    }

    // "It is repelled.."
    // treat as a miss
    if suffix(msg, b" is repelled.") {
        let who = who_before(b" is repelled.".len());
        borg_react(st, msg, &tagged(b"MISS_BY:", &who));
        return true;
    }

    // "It hits you." (etc)
    let hit = patterns(&st.messages.hit_by)
        .find(|m| borg_message_contains(msg, m))
        .and_then(|m| strstr(msg, m.p1.as_deref().expect("p1")));
    if let Some(start) = hit {
        // `strnfmt(who, start - msg, "%s", msg)`
        let who = who_text(start, msg);
        borg_react(st, msg, &tagged(b"HIT_BY:", &who));

        // If I was hit, then I am not on a glyph
        if st.glyph.track.num != 0 {
            // erase them all and allow the borg to scan the screen and
            // rebuild the array. He won't see the one under him though.
            // So a special check must be made.
            rebuild_glyphs(st);
        }
        return true;
    }

    // get rid of the messages that aren't for invisible spells (C tests
    // this inside the loop, before the first entry)
    if patterns(&st.messages.spell_invis).next().is_some()
        && (prefix(msg, b"Something ") || prefix(msg, b"You "))
    {
        let found = patterns(&st.messages.spell_invis)
            .find(|m| borg_message_contains(msg, &m.pattern))
            .map(|m| m.spell);
        if let Some(spell) = found {
            borg_react(st, msg, &tagged(format!("SPELL_{:03}:", spell.0).as_bytes(), b"Something"));
            return true;
        }
    }
    let spell = patterns(&st.messages.spell)
        .find(|m| borg_message_contains(msg, &m.pattern))
        .map(|m| (m.spell, strstr(msg, m.pattern.p1.as_deref().expect("p1"))));
    if let Some((spell, Some(start))) = spell {
        // `strnfmt(who, start - msg, "%s", msg)`
        let who = who_text(start, msg);
        borg_react(st, msg, &tagged(format!("SPELL_{:03}:", spell.0).as_bytes(), &who));
        return true;
    }

    // States: (message ending, tag)
    const STATES: [(&[u8], &[u8]); 8] = [
        // State -- Asleep
        (b" falls asleep!", b"STATE_SLEEP:"),
        // State -- confused
        (b" looks confused.", b"STATE_CONFUSED:"),
        // State -- confused
        (b" looks more confused.", b"STATE_CONFUSED:"),
        // State -- Not Asleep
        (b" wakes up.", b"STATE_AWAKE:"),
        // State -- Afraid
        (b" flees in terror!", b"STATE__FEAR:"),
        // State -- Not Afraid
        (b" recovers his courage.", b"STATE__BOLD:"),
        (b" recovers her courage.", b"STATE__BOLD:"),
        (b" recovers its courage.", b"STATE__BOLD:"),
    ];
    for (s, tag) in STATES {
        if suffix(msg, s) {
            let who = who_before(s.len());
            borg_react(st, msg, &tagged(tag, &who));
            return true;
        }
    }

    false
}

/// Parse a message, piece of a message, or set of messages
/// (`borg_parse`). `None` (C: NULL) flushes the collected message.
///
/// We must handle long messages which are "split" into multiple
/// pieces, and also multiple messages which may be "combined"
/// into a single set of messages.
pub fn borg_parse(st: &mut BorgState, msg: Option<&[u8]>) {
    // Note the long message
    if st.cfg(BORG_VERBOSE) != 0 {
        if let Some(m) = msg {
            let mut note = b"# Parsing msg <".to_vec();
            note.extend_from_slice(fmt_arg(m));
            note.push(b'>');
            borg_note_bytes(&st.log, &note);
        }
    }

    // `msg[0]` (NUL for an empty text)
    let first = msg.map(|m| m.first().copied().unwrap_or(0));

    // Flush messages
    if st.messages.parse_len != 0 && first != Some(b' ') {
        let len = st.messages.parse_len;
        let mut j: i32 = 0;

        // Split out punctuation
        let mut i: i32 = 0;
        while i < len - 1 {
            let c = st.messages.parse_buf[i as usize];
            // Check for punctuation; require space
            if (c == b'.' || c == b'!' || c == b'?' || c == b'"')
                && st.messages.parse_buf[(i + 1) as usize] == b' '
            {
                // Parse fragment (C terminates it at i + 1 and restores
                // the space afterwards)
                let frag = st.messages.parse_buf[j as usize..(i + 1) as usize].to_vec();
                borg_parse_aux(st, &frag, (i + 1) - j);

                // Advance past spaces
                j = i + 2;
                while st.messages.parse_buf[j as usize] == b' ' {
                    j += 1;
                }
            }
            i += 1;
        }

        // Parse tail
        let tail = cstr(&st.messages.parse_buf[j as usize..]).to_vec();
        borg_parse_aux(st, &tail, len - j);

        // Forget
        st.messages.parse_len = 0;
    }

    let m = &mut st.messages;
    match msg {
        // No message: start over
        None => m.parse_len = 0,
        // Continued message: collect, verify, and grow
        Some(text) if first == Some(b' ') => {
            let len = m.parse_len as usize;
            let n = strnfmt_s(&mut m.parse_buf[len..], PARSE_BUF_SIZE - len, text);
            m.parse_len = (len + n) as i32;
        }
        // New message: collect, verify, and grow
        Some(text) => m.parse_len = strnfmt_s(&mut m.parse_buf, PARSE_BUF_SIZE, text) as i32,
    }
}
