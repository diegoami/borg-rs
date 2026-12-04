//! The Borg's random draws (Track O, O8).
//!
//! A function that draws takes the generator as a parameter, `rng: &mut
//! dyn Draw`. In play the generator is `engine::GameRng`, which draws from
//! the game's generator: while the Borg thinks, that generator runs in
//! its simple mode on the Borg's own seed (`borg.rs`, the swap around
//! `borg_think`), so the number, order and results of the draws are the
//! donor's. Tests use `QuickRng`, the same simple mode written in Rust.

/// A source of `randint0` draws.
pub trait Draw {
    /// `randint0(m)` (z-rand.h): a number in `0..m` (0 when `m <= 1`).
    fn randint0(&mut self, m: u32) -> i32;
}

/// z-rand.c's simple generator (`Rand_quick`), with its state
/// (`Rand_value`): what the game's generator is while the Borg thinks.
#[cfg(test)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuickRng {
    pub value: u32,
}

#[cfg(test)]
impl Draw for QuickRng {
    /// `Rand_div(m)` in the simple mode.
    fn randint0(&mut self, m: u32) -> i32 {
        assert!(m <= 0x1000_0000, "randint0({m}): Rand_div would divide by zero");
        if m <= 1 {
            return 0;
        }
        let n = 0x1000_0000 / m;
        loop {
            // LCRNG(X): (X) * 1103515245 + 12345
            self.value = self.value.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let r = ((self.value >> 4) & 0x0FFF_FFFF) / n;
            if r < m {
                return r as i32;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_rng_follows_z_rand() {
        // Worked by hand from z-rand.c: Rand_value = 1 cycles to
        // 1103527590; (1103527590 >> 4) & 0x0FFFFFFF = 68970474;
        // n = 0x10000000 / 100 = 2684354; 68970474 / 2684354 = 25.
        let mut r = QuickRng { value: 1 };
        assert_eq!(r.randint0(100), 25);
        assert_eq!(r.value, 1_103_527_590);
        // m <= 1 draws nothing.
        let mut r = QuickRng { value: 7 };
        assert_eq!(r.randint0(1), 0);
        assert_eq!(r.randint0(0), 0);
        assert_eq!(r.value, 7);
        // Draws stay below m.
        let mut r = QuickRng { value: 12345 };
        for m in [2u32, 3, 10, 100, 500, 0x1000_0000] {
            for _ in 0..100 {
                assert!((r.randint0(m) as u32) < m);
            }
        }
    }
}
