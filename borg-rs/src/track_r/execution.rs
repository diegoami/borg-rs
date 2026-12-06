//! Apply selected Borg commands through the engine input queue.

use super::{effects::Effect, magic_play::TestPrompt, observe, observing};
use super::floor_items::{Flow, Purpose};
use super::twitchy::Move;
use super::recall::Answer;
use crate::borg_flow;
use crate::borg_flow_take::GOAL_TAKE;
use crate::borg_io::{borg_keypress, borg_keypresses, borg_note, ESCAPE, KC_ENTER};
use crate::headers::ui_event_h::keycode_t;
use crate::state::BorgState;

pub(crate) enum ThinkCommand {
    Save,
    RevertShape,
}

impl ThinkCommand {
    pub(crate) fn enqueue(self, st: &mut BorgState) {
        for &key in self.keys() {
            borg_keypress(st, key);
        }
    }

    fn keys(self) -> &'static [keycode_t] {
        match self {
            Self::Save => &[ESCAPE, ESCAPE, b'^' as keycode_t, b'S' as keycode_t, ESCAPE, ESCAPE],
            Self::RevertShape => &[b'v' as keycode_t, b'r' as keycode_t],
        }
    }
}

pub(crate) enum DeviceCommand {
    Zap,
    Use,
    Aim,
    Activate,
    ZapUnknown,
    AimUnknown,
}

impl DeviceCommand {
    pub(crate) fn enqueue(self, st: &mut BorgState) {
        for key in self.keys(super::PATCHED_V17) {
            borg_keypress(st, key);
        }
    }

    fn keys(&self, patched_v17: bool) -> impl Iterator<Item = keycode_t> {
        let (command, repeat_count) = match self {
            Self::Zap => (b'z', patched_v17),
            Self::Use => (b'u', patched_v17),
            Self::Aim => (b'a', patched_v17),
            Self::Activate => (b'A', patched_v17),
            Self::ZapUnknown => (b'z', false),
            Self::AimUnknown => (b'a', false),
        };
        [b'0'.into(), b'1'.into(), KC_ENTER, command.into()]
            .into_iter()
            .skip(if repeat_count { 0 } else { 3 })
    }
}

pub(crate) fn enqueue_spell_test_prompt(st: &mut BorgState, prompt: TestPrompt) {
    let keys: &[u8] = match prompt {
        TestPrompt::None => &[],
        TestPrompt::SelfTarget => b"*t",
        TestPrompt::MonsterType => b"h",
    };
    let start = observing().then(|| st.io.queued_position());
    borg_keypresses(st, keys);
    if let Some(start) = start {
        observe(Effect::MagicTestPrompt {
            prompt,
            queue_matches: st.io.queued_since(start).eq(keys.iter().copied().map(keycode_t::from)),
        });
    }
}

pub(crate) fn execute_floor_item_flow(st: &mut BorgState, nearness: i32, plan: Flow) -> bool {
    let count = st.flow.temp_n;
    borg_flow::borg_flow_clear(st);

    let mut index = 0;
    while index < i32::from(st.flow.temp_n) {
        let (y, x) = st.flow.temp_at(index as usize);
        borg_flow::borg_flow_enqueue_grid(st, y, x);
        index += 1;
    }

    borg_flow::borg_flow_spread(st, nearness, true, plan.avoid_unknown, false, -1, plan.sneak);
    let label = match plan.purpose {
        Purpose::Collect => c"item",
        Purpose::StairScum => c"Scum item",
    };
    let goal = i32::from(GOAL_TAKE);
    let committed = borg_flow::borg_flow_commit(st, label, goal);
    let moved = committed && borg_flow::borg_flow_old(st, goal);
    observe(Effect::FloorItemFlow { purpose: plan.purpose, count, committed, moved });
    moved
}

pub(crate) fn enqueue_twitchy_move(st: &mut BorgState, action: Move) {
    let mut keys = [0; 5];
    let count = match action {
        Move::Rest => {
            keys = [keycode_t::from(b'R'), keycode_t::from(b'1'), keycode_t::from(b'0'), keycode_t::from(b'0'), KC_ENTER];
            5
        }
        Move::Direction { direction, dig_first: true } => {
            keys[0] = keycode_t::from(b'+');
            keys[1] = (direction + i32::from(b'0')) as keycode_t;
            2
        }
        Move::Direction { direction, dig_first: false } => {
            keys[0] = (direction + i32::from(b'0')) as keycode_t;
            1
        }
    };
    let start = observing().then(|| st.io.queued_position());
    for &press in &keys[..count] {
        borg_keypress(st, press);
    }
    if let Some(start) = start {
        observe(Effect::TwitchyKeys {
            action, queue_matches: st.io.queued_since(start).eq(keys[..count].iter().copied()),
        });
    }
}

pub(crate) fn enqueue_recall_answer(st: &mut BorgState, answer: Answer) {
    observe(Effect::RecallAnswer(answer));
    let prompt = match answer {
        Answer::NoPrompt => None,
        Answer::KeepDepth => Some(("# Not resetting recall depth.", b'n')),
        Answer::KeepEndgameDepth => Some(("# Not Resetting recall depth.", b'n')),
        Answer::ResetDepth => Some(("# Resetting recall depth.", b'y')),
    };
    if let Some((note, key)) = prompt {
        borg_note(st, note);
        borg_keypress(st, key.into());
    }
    borg_keypress(st, ESCAPE);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn think_commands_expand_to_the_donor_keys() {
        assert_eq!(ThinkCommand::Save.keys(), [ESCAPE, ESCAPE, 94, 83, ESCAPE, ESCAPE]);
        assert_eq!(ThinkCommand::RevertShape.keys(), [118, 114]);
    }

    #[test]
    fn device_commands_add_one_repeat_only_for_the_carried_paths() {
        for (command, key) in [
            (DeviceCommand::Zap, b'z'),
            (DeviceCommand::Use, b'u'),
            (DeviceCommand::Aim, b'a'),
            (DeviceCommand::Activate, b'A'),
        ] {
            assert!(command.keys(false).eq([key.into()]));
            assert!(command.keys(true).eq([b'0'.into(), b'1'.into(), KC_ENTER, key.into()]));
        }
        assert!(DeviceCommand::ZapUnknown.keys(true).eq([b'z'.into()]));
        assert!(DeviceCommand::AimUnknown.keys(true).eq([b'a'.into()]));
    }
}
