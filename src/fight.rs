//! Brawls: when two pets meet, they sometimes trade blows until one is sent flying.

use crate::pet::Rng;

/// Chance that a meeting turns into a fight.
pub const CHANCE: f32 = 0.4;
/// Seconds before a pet reacts to a neighbour again, after passing by or after a fight.
pub const PASSED: f32 = 8.0;
pub const RESTED: f32 = 25.0;

pub struct Fight {
    /// The two fighters, by overlay window: positions in the cast can change.
    pub who: [u32; 2],
    /// Which of them is striking.
    pub striker: usize,
    pub winner: usize,
    blows: u32,
    left: f32,
    pub length: f32,
}

#[derive(Debug, PartialEq)]
pub enum Beat {
    Going,
    /// The other one strikes now; follow with `strike`.
    Swap,
    Over,
}

impl Fight {
    /// `levels` tip the odds: each level counts as much again as the first.
    pub fn new(who: [u32; 2], levels: [u32; 2], rng: &mut Rng) -> Fight {
        let [a, b] = levels.map(|l| (l + 1) as f32);
        let winner = if rng.chance(a / (a + b)) { 0 } else { 1 };
        // The last blow must be the winner's, so choose who opens accordingly.
        let blows = 3 + rng.below(4) as u32;
        let striker = if blows % 2 == 1 { winner } else { 1 - winner };
        Fight { who, striker, winner, blows, left: 0.0, length: 1.0 }
    }

    pub fn strike(&mut self, length: f32) {
        self.blows -= 1;
        (self.left, self.length) = (length, length);
    }

    pub fn advance(&mut self, dt: f32) -> Beat {
        self.left -= dt;
        if self.left > 0.0 {
            Beat::Going
        } else if self.blows == 0 {
            Beat::Over
        } else {
            self.striker = 1 - self.striker;
            Beat::Swap
        }
    }

    /// How far into the current lunge: 0 at rest, 1 at full stretch.
    pub fn lunge(&self) -> f32 {
        (std::f32::consts::PI * (1.0 - self.left / self.length)).sin().max(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_winner_strikes_last_and_levels_help() {
        let mut rng = Rng::new(99);
        let mut upsets = 0;
        for _ in 0..2000 {
            let mut f = Fight::new([1, 2], [0, 2], &mut rng);
            f.strike(0.5);
            let mut blows = 1;
            loop {
                match f.advance(0.1) {
                    Beat::Going => assert!((0.0..=1.0).contains(&f.lunge())),
                    Beat::Swap => {
                        f.strike(0.5);
                        blows += 1;
                    }
                    Beat::Over => break,
                }
            }
            assert!((3..=6).contains(&blows));
            assert_eq!(f.striker, f.winner);
            upsets += (f.winner == 0) as u32;
        }
        assert!((400..600).contains(&upsets), "expected about a quarter, got {upsets}");
    }
}
