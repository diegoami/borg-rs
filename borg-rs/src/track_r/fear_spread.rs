//! Spatial falloff for monster and regional danger.

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct GridBand {
    pub radius: i32,
    pub score: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct GridPlan(pub [GridBand; 5]);

impl GridPlan {
    pub(crate) fn based_on(level: i32, score: i32) -> Self {
        let score = if level == 50 { score * 5 / 10 } else { score };
        Self([(6, 8), (4, 5), (2, 3), (1, 2), (0, 1)].map(|(radius, divisor)| GridBand {
            radius,
            score: score / divisor,
        }))
    }
}

impl fmt::Display for GridPlan {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{:?}\"", self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RegionPlan(pub [(i32, i32, i32); 9]);

impl RegionPlan {
    pub(crate) fn based_on(y: i32, x: i32, score: i32) -> Self {
        let y = y / 11;
        let x = x / 11;
        let north = if y > 0 { y - 1 } else { 0 };
        let south = if y < 5 { y + 1 } else { 5 };
        let west = if x > 0 { x - 1 } else { 0 };
        let east = if x < 17 { x + 1 } else { 17 };
        Self([
            (y, x, score),
            (y, west, score),
            (y, east, score),
            (north, x, score / 2),
            (south, x, score / 2),
            (north, west, score / 2),
            (north, east, score / 3),
            (south, west, score / 3),
            (south, east, score / 3),
        ])
    }
}

impl fmt::Display for RegionPlan {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{:?}\"", self.0)
    }
}

#[cfg(test)]
#[test]
fn fear_spread_keeps_repeated_edge_updates_and_signed_truncation() {
    let plan = RegionPlan::based_on(0, 0, -11);
    assert_eq!(plan.0, [
        (0, 0, -11), (0, 0, -11), (0, 1, -11),
        (0, 0, -5), (1, 0, -5), (0, 0, -5),
        (0, 1, -3), (1, 0, -3), (1, 1, -3),
    ]);
    let [outer, _, middle, _, center] = GridPlan::based_on(50, -21).0;
    assert_eq!(outer, GridBand { radius: 6, score: -1 });
    assert_eq!(middle, GridBand { radius: 2, score: -3 });
    assert_eq!(center, GridBand { radius: 0, score: -10 });
}
