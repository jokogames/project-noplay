//! The organism's outline, shaped by what it has assimilated. Each kind of creature pulls the
//! membrane towards a form of its own, as much as its share of the organism's diet: amoebas make
//! it lobed and soft, flagellates draw it into a teardrop, ciliates fringe it, cogs give it teeth,
//! eyes bulge it into a lens, diatoms stiffen it into a hexagon. A newborn is round.

use crate::creatures::{KINDS, Kind};
use std::f32::consts::{PI, TAU};

/// How strongly each kind of creature shapes the organism, from 0 to 1, indexed like `KINDS`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shape {
    weights: [f32; KINDS.len()],
}

impl Shape {
    /// The shape a diet leads to: each kind weighs its share of what was assimilated, and the
    /// whole weighs how much was assimilated at all, so that the first few meals only hint at it.
    pub fn from_counts(counts: &[u32; KINDS.len()]) -> Self {
        let total: u32 = counts.iter().sum();
        let mut weights = [0.0; KINDS.len()];
        if total == 0 {
            return Self { weights };
        }
        let maturity = 1.0 - (-(total as f32) / 6.0).exp();
        for (weight, count) in weights.iter_mut().zip(counts) {
            *weight = *count as f32 / total as f32 * maturity;
        }
        Self { weights }
    }

    pub fn weight(&self, kind: Kind) -> f32 {
        self.weights[kind.index()]
    }

    /// Moves a fraction `k` (0 to 1) of the way towards `target`.
    pub fn ease_towards(&mut self, target: &Shape, k: f32) {
        let k = k.clamp(0.0, 1.0);
        for (weight, goal) in self.weights.iter_mut().zip(target.weights) {
            *weight += (goal - *weight) * k;
        }
    }

    /// How much the membrane still breathes and ripples: diatoms make it rigid.
    pub fn suppleness(&self) -> f32 {
        1.0 - 0.8 * self.weight(Kind::Diatom)
    }

    /// The outline's radius, as a multiple of the organism's radius (1 is a circle), at an angle
    /// `relative` to its heading. `body` is the same angle in the organism's own slowly turning
    /// frame, so that teeth and facets turn with it rather than with where it goes.
    pub fn outline(&self, relative: f32, body: f32, t: f32) -> f32 {
        let ahead = relative.cos();
        let amoeba =
            0.12 * (2.0 * body + t * 0.35).sin() + 0.08 * (3.0 * body - t * 0.23 + 2.0).sin();
        // Long, round in front and pointed behind.
        let flagellate = 0.16 * (2.0 * relative).cos() + 0.28 * (-ahead).max(0.0).powi(8);
        let ciliate = 0.035 * (24.0 * body + t * 2.0).sin();
        // Smoothed square teeth, ten of them.
        let cog = 0.07 * ((10.0 * body).sin() * 3.0).clamp(-1.0, 1.0);
        // A lens bulging forward, a little flatter behind.
        let eye = 0.2 * ahead.max(0.0).powi(3) - 0.05;
        let diatom = hexagon(body) - 1.0;
        1.0 + self.weight(Kind::Amoeba) * amoeba
            + self.weight(Kind::Flagellate) * flagellate
            + self.weight(Kind::Ciliate) * ciliate
            + self.weight(Kind::Cog) * cog
            + self.weight(Kind::Eye) * eye
            + self.weight(Kind::Diatom) * diatom
    }
}

/// A regular hexagon's radius at an angle, scaled so that its average radius is about 1.
fn hexagon(angle: f32) -> f32 {
    let sector = TAU / 6.0;
    let within = angle.rem_euclid(sector) - sector / 2.0;
    // 1.1007 is the inverse of the mean of the apothem over the radius at each angle.
    (PI / 6.0).cos() / within.cos() * 1.1007
}

#[cfg(test)]
mod tests {
    use super::*;

    fn samples() -> impl Iterator<Item = (f32, f32, f32)> {
        (0..72).flat_map(|i| {
            let a = i as f32 / 72.0 * TAU;
            [(a, a + 1.3, 0.0), (a, a * 0.5, 17.3), (-a, a, 123.4)]
        })
    }

    #[test]
    fn newborn_is_round() {
        let shape = Shape::from_counts(&[0; 6]);
        for (relative, body, t) in samples() {
            assert!((shape.outline(relative, body, t) - 1.0).abs() < 1e-6);
        }
        assert_eq!(shape.suppleness(), 1.0);
    }

    #[test]
    fn weights_follow_the_diet() {
        let shape = Shape::from_counts(&[6, 0, 2, 0, 0, 0]);
        assert!(shape.weight(Kind::Amoeba) > shape.weight(Kind::Ciliate));
        assert!(shape.weight(Kind::Ciliate) > 0.0);
        assert_eq!(shape.weight(Kind::Cog), 0.0);
        let sum: f32 = KINDS.iter().map(|k| shape.weight(*k)).sum();
        assert!(sum > 0.7 && sum <= 1.0);
    }

    #[test]
    fn first_meals_only_hint() {
        let one = Shape::from_counts(&[0, 1, 0, 0, 0, 0]);
        let many = Shape::from_counts(&[0, 20, 0, 0, 0, 0]);
        assert!(one.weight(Kind::Flagellate) < 0.2);
        assert!(many.weight(Kind::Flagellate) > 0.95);
    }

    #[test]
    fn outline_stays_reasonable_for_any_diet() {
        for kind in KINDS {
            let mut counts = [0; 6];
            counts[kind.index()] = 50;
            let shape = Shape::from_counts(&counts);
            for (relative, body, t) in samples() {
                let r = shape.outline(relative, body, t);
                assert!((0.75..1.45).contains(&r), "{kind:?}: {r}");
            }
        }
        let mixed = Shape::from_counts(&[8; 6]);
        for (relative, body, t) in samples() {
            assert!((0.8..1.3).contains(&mixed.outline(relative, body, t)));
        }
    }

    #[test]
    fn flagellates_make_a_teardrop() {
        let shape = Shape::from_counts(&[0, 30, 0, 0, 0, 0]);
        let front = shape.outline(0.0, 0.0, 0.0);
        let back = shape.outline(PI, 0.0, 0.0);
        let side = shape.outline(PI / 2.0, 0.0, 0.0);
        assert!(back > front && front > side);
    }

    #[test]
    fn eyes_bulge_forward() {
        let shape = Shape::from_counts(&[0, 0, 0, 0, 30, 0]);
        assert!(shape.outline(0.0, 0.0, 0.0) > shape.outline(PI, 0.0, 0.0) + 0.15);
    }

    #[test]
    fn diatoms_make_a_rigid_hexagon() {
        let shape = Shape::from_counts(&[0, 0, 0, 0, 0, 30]);
        let corner = shape.outline(0.0, 0.0, 0.0);
        let edge = shape.outline(0.0, PI / 6.0, 0.0);
        assert!(corner > edge + 0.1);
        assert!(shape.suppleness() < 0.3);
    }

    #[test]
    fn hexagon_averages_to_one() {
        let mean: f32 = (0..600)
            .map(|i| hexagon(i as f32 / 600.0 * TAU))
            .sum::<f32>()
            / 600.0;
        assert!((mean - 1.0).abs() < 0.01, "{mean}");
    }

    #[test]
    fn easing_converges() {
        let mut shape = Shape::default();
        let target = Shape::from_counts(&[3, 1, 0, 4, 0, 2]);
        for _ in 0..200 {
            shape.ease_towards(&target, 0.1);
        }
        for kind in KINDS {
            assert!((shape.weight(kind) - target.weight(kind)).abs() < 1e-4);
        }
    }
}
