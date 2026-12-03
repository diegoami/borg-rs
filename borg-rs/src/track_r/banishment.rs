//! Mass Banishment and periodic removal of overpopulated monster groups.

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    MassDanger {
        danger: i32,
        avoidance: i32,
        simulation: bool,
    },
    MassStrain {
        strain: i32,
        hp: i32,
    },
    Improvement {
        before: i32,
        after: i32,
        limit: i32,
    },
    EvilDanger {
        danger: i32,
        avoidance: i32,
    },
    ArtifactHp(i32),
    WoundedUnique {
        unique: bool,
        injury: i32,
    },
    SymbolHealth {
        hp: i32,
        minimum: i32,
    },
    SymbolThreat {
        threat: i32,
        max_hp: i32,
    },
    SymbolStrain {
        count: i32,
        hp: i32,
    },
    SymbolPit(i32),
    SymbolQuiet {
        danger: i32,
        avoidance: i32,
    },
    SymbolImmediate {
        danger: i32,
        avoidance: i32,
        depth: i32,
    },
    SymbolRemaining {
        remaining: i32,
        avoidance: i32,
    },
    NastyHealth {
        hp: i32,
        max_hp: i32,
    },
    NastyDepth(i32),
    NastyDanger {
        danger: i32,
        avoidance: i32,
    },
    NastyCount {
        population: i32,
        limit: i32,
    },
}

impl Check {
    pub(crate) fn allowed(self) -> bool {
        match self {
            Self::MassDanger {
                danger,
                avoidance,
                simulation,
            } => !simulation || danger >= avoidance * 12 / 10,
            Self::MassStrain { strain, hp } => strain * 12 / 10 < hp,
            Self::Improvement {
                before,
                after,
                limit,
            } => before > after && after <= limit,
            Self::EvilDanger { danger, avoidance } => danger >= avoidance / 10,
            Self::ArtifactHp(hp) => hp > 100,
            Self::WoundedUnique { unique, injury } => unique && injury > 60,
            Self::SymbolHealth { hp, minimum } => hp >= minimum,
            Self::SymbolThreat { threat, max_hp } => threat >= max_hp * 3,
            Self::SymbolStrain { count, hp } => (count * 4) * 12 / 10 < hp,
            Self::SymbolPit(count) => count < 75,
            Self::SymbolQuiet { danger, avoidance } => danger <= avoidance / 5,
            Self::SymbolImmediate {
                danger,
                avoidance,
                depth,
            } => danger >= avoidance * 7 / 10 && (depth <= 75 || danger >= avoidance * 6 / 10),
            Self::SymbolRemaining {
                remaining,
                avoidance,
            } => remaining > avoidance / 2,
            Self::NastyHealth { hp, max_hp } => hp >= 250 && hp >= max_hp * 7 / 10,
            Self::NastyDepth(depth) => depth >= 25,
            Self::NastyDanger { danger, avoidance } => danger <= avoidance / 4,
            Self::NastyCount { population, limit } => population >= limit,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MassProjection {
    pub danger: i32,
    pub removed: i32,
    pub strain: i32,
    pub unique: i32,
}

impl MassProjection {
    pub(crate) fn adjusted(self) -> i32 {
        let projected = (self.danger - self.removed).max(0) + self.strain;
        if self.unique >= 10 && self.strain / 3 > 8 {
            projected * 6 / 10
        } else {
            projected
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SymbolRank {
    pub maximum: i32,
    pub immediate: u8,
    pub level: u8,
    pub remaining: i32,
}

impl std::fmt::Display for SymbolRank {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "\"{self:?}\"")
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SymbolThreat {
    pub symbol: u8,
    pub immediate: i32,
    pub level: i32,
    pub total_immediate: i32,
}

impl SymbolRank {
    pub(crate) fn advance(mut self, candidate: SymbolThreat) -> Self {
        if candidate.immediate > self.maximum {
            self.maximum = candidate.immediate;
            self.immediate = candidate.symbol;
            self.remaining = candidate.total_immediate - candidate.immediate;
        }
        if candidate.level > self.maximum {
            self.maximum = candidate.level;
            self.level = candidate.symbol;
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::{SymbolRank, SymbolThreat};

    #[test]
    fn symbol_ranks_share_the_maximum_and_keep_the_first_tie() {
        let start = SymbolRank {
            maximum: 1,
            immediate: 0,
            level: 0,
            remaining: 0,
        };
        let first = start.advance(SymbolThreat {
            symbol: b'o',
            immediate: 50,
            level: 150,
            total_immediate: 220,
        });
        assert_eq!(
            first,
            SymbolRank {
                maximum: 150,
                immediate: b'o',
                level: b'o',
                remaining: 170
            }
        );

        let tied = first.advance(SymbolThreat {
            symbol: b'D',
            immediate: 100,
            level: 150,
            total_immediate: 220,
        });
        assert_eq!(tied, first);

        let next = tied.advance(SymbolThreat {
            symbol: b'U',
            immediate: 190,
            level: 190,
            total_immediate: 220,
        });
        assert_eq!(
            next,
            SymbolRank {
                maximum: 190,
                immediate: b'U',
                level: b'o',
                remaining: 30
            }
        );
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct EvilProjection {
    pub remaining: i32,
    pub removed: i32,
    pub unique: i32,
    pub hp: i32,
    pub depth: i32,
}

impl EvilProjection {
    pub(crate) fn adjusted(self) -> i32 {
        let protect_questor = self.unique >= 10
            && match self.depth {
                99 => self.hp > 250,
                100 => self.hp > 350,
                _ => false,
            };
        if self.removed == 0 || protect_questor {
            9999
        } else {
            self.remaining.max(0)
        }
    }
}

#[cfg(test)]
#[test]
fn evil_projection_keeps_questor_hp_boundaries_and_empty_removals() {
    let projection = EvilProjection {
        remaining: -4,
        removed: 1,
        unique: 10,
        hp: 250,
        depth: 99,
    };
    assert_eq!(projection.adjusted(), 0);
    assert_eq!(EvilProjection { hp: 251, ..projection }.adjusted(), 9999);
    assert_eq!(EvilProjection { remaining: 9, hp: 350, depth: 100, ..projection }.adjusted(), 9);
    assert_eq!(EvilProjection { hp: 351, depth: 100, ..projection }.adjusted(), 9999);
    assert_eq!(EvilProjection { unique: 9, hp: 351, depth: 100, ..projection }.adjusted(), 0);
    assert_eq!(EvilProjection { removed: 0, ..projection }.adjusted(), 9999);
}
