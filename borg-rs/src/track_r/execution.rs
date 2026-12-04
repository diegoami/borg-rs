//! Apply selected Borg commands through the engine input queue.

use super::{effects::Effect, magic_play::TestPrompt, observe, observing};
use crate::borg_io::{borg_keypress, borg_keypresses, ESCAPE};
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn think_commands_expand_to_the_donor_keys() {
        assert_eq!(ThinkCommand::Save.keys(), [ESCAPE, ESCAPE, 94, 83, ESCAPE, ESCAPE]);
        assert_eq!(ThinkCommand::RevertShape.keys(), [118, 114]);
    }
}
