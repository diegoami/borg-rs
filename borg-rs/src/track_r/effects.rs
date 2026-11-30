//! Ordered observations made at the native boundary after a draw or effect.

use std::io::{self, Write};

use super::recovery::{RestEffect, RestKind};

#[derive(Clone, Copy)]
pub(crate) enum Effect {
    RecoveryDraw(i32),
    Rest { kind: RestKind, effect: RestEffect },
    Desperate(bool),
    StairFlow { up: bool, note: &'static str, succeeded: bool },
}

impl Effect {
    pub(super) fn write(self, mut out: impl Write) -> io::Result<()> {
        match self {
            Self::RecoveryDraw(draw) => {
                writeln!(out, "{{\"event\":\"recovery_draw\",\"draw\":{draw}}}")
            }
            Self::Rest { kind, effect } => {
                let (label, command) = match effect {
                    RestEffect::NoteHealing | RestEffect::NoteMana => ("note", None),
                    RestEffect::RestUntil(command) => ("keys", Some(command)),
                    RestEffect::ResetBounceTimer => ("reset_bounce", None),
                    RestEffect::ResetInvisibilityTimer => ("reset_invisibility", None),
                    RestEffect::LeaveShop => ("leave_shop", None),
                };
                let kind = match kind {
                    RestKind::Healing => "healing",
                    RestKind::Mana => "mana",
                };
                if let Some(command) = command {
                    writeln!(
                        out,
                        "{{\"event\":\"rest\",\"kind\":\"{kind}\",\"effect\":\"{label}\",\"command\":{command}}}"
                    )
                } else {
                    writeln!(
                        out,
                        "{{\"event\":\"rest\",\"kind\":\"{kind}\",\"effect\":\"{label}\"}}"
                    )
                }
            }
            Self::Desperate(active) => {
                writeln!(out, "{{\"event\":\"desperate\",\"active\":{active}}}")
            }
            Self::StairFlow { up, note, succeeded } => {
                writeln!(
                    out,
                    "{{\"event\":\"stair_flow\",\"up\":{up},\"note\":{note:?},\"succeeded\":{succeeded}}}"
                )
            }
        }
    }
}
