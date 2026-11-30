//! The Track R boundary owns dispatch and observation. Assessment has only
//! typed inputs and cannot read the engine, draw RNG, or enqueue keys.

use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::Path;
use std::sync::{Mutex, OnceLock};

pub(crate) mod assessment;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Off,
    Check,
    Switch,
}

impl Mode {
    fn selected() -> Self {
        static MODE: OnceLock<Mode> = OnceLock::new();
        *MODE.get_or_init(|| match std::env::var_os("BORG_SHADOW").as_deref() {
            None => Self::Off,
            Some(mode) if mode == "off" => Self::Off,
            Some(mode) if mode == "check" => Self::Check,
            Some(mode) if mode == "switch" => Self::Switch,
            Some(mode) => {
                eprintln!("borg: invalid BORG_SHADOW {mode:?}; expected off, check, or switch");
                std::process::exit(2);
            }
        })
    }

    fn label(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Check => "check",
            Self::Switch => "switch",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Mismatch {
    feature: u8,
    native: bool,
    candidate: bool,
}

#[derive(Default)]
struct WallAudit {
    calls: u64,
    mismatches: u64,
    first: Option<Mismatch>,
}

impl WallAudit {
    fn compare(&mut self, mode: Mode, feature: u8, native: bool, candidate: bool) -> bool {
        self.calls += 1;
        if native != candidate {
            self.mismatches += 1;
            if self.first.is_none() {
                let mismatch = Mismatch { feature, native, candidate };
                self.first = Some(mismatch);
                let _ = writeln!(io::stderr().lock(), "Track R wall_like mismatch: {mismatch:?}");
            }
        }
        // The native predicate is pure here. The switch arm also measures
        // it, but the candidate supplies the decision.
        if mode == Mode::Switch { candidate } else { native }
    }

    fn write(&self, mode: Mode, mut file: impl Write) -> io::Result<()> {
        writeln!(file, "{{\"schema\":\"borg-rs/track-r-r1@1\",\"mode\":\"{}\",", mode.label())?;
        write!(file, "\"wall_like\":{{\"calls\":{},\"mismatches\":{},\"first\":", self.calls, self.mismatches)?;
        if let Some(Mismatch { feature, native, candidate }) = self.first {
            write!(file, "{{\"feature\":{feature},\"native\":{native},\"candidate\":{candidate}}}")?;
        } else {
            file.write_all(b"null")?;
        }
        writeln!(file, "}}}}")
    }
}

static WALL: Mutex<WallAudit> = Mutex::new(WallAudit { calls: 0, mismatches: 0, first: None });

pub(crate) fn wall_like(feature: u8, native: fn(u32) -> bool) -> bool {
    let native = native(feature.into());
    let mode = Mode::selected();
    if mode == Mode::Off {
        return native;
    }
    let candidate = assessment::wall_like(feature.into());
    WALL.lock().unwrap().compare(mode, feature, native, candidate)
}

// Called by the build-only borgh adapter. Normal gameplay never opens a
// receipt. The per-process counters also cover multiple lives in one run.
#[allow(dead_code)]
pub(crate) fn write_receipt(summary: Option<&Path>) -> io::Result<()> {
    let mode = Mode::selected();
    if mode == Mode::Off {
        return Ok(());
    }
    let summary = summary.ok_or_else(|| io::Error::other("BORG_SHADOW requires -summary"))?;
    let path = summary.with_file_name("track-r.json");
    let file = OpenOptions::new().write(true).create_new(true).open(path)?;
    WALL.lock().unwrap().write(mode, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mismatch_counts_and_controls_which_result_is_used() {
        let mut audit = WallAudit::default();
        assert!(audit.compare(Mode::Check, 21, true, false));
        assert!(!audit.compare(Mode::Switch, 16, true, false));
        assert!(audit.compare(Mode::Switch, 21, true, true));
        assert_eq!((audit.calls, audit.mismatches), (3, 2));
        assert_eq!(audit.first, Some(Mismatch { feature: 21, native: true, candidate: false }));
    }
}
