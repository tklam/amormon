//! The pomodoro timer: quiet company while you focus, and livelier and livelier company
//! when it is time to get up and stretch.

use crate::pet::Mood;
use std::time::Duration;

/// The last part of the focus time, when the characters begin to stir.
const STIRRING: f32 = 0.1;

pub struct Pomodoro {
    focus: Duration,
    rest: Duration,
    on_break: bool,
    elapsed: Duration,
}

fn minutes(n: u64) -> String {
    format!("{n} minute{}", if n == 1 { "" } else { "s" })
}

impl Pomodoro {
    /// Starts with the focus time. Both lengths are in minutes.
    pub fn new(focus: usize, rest: usize) -> Self {
        let length = |m: usize| Duration::from_secs(m as u64 * 60);
        Pomodoro { focus: length(focus), rest: length(rest), on_break: false, elapsed: Duration::ZERO }
    }

    fn length(&self) -> Duration {
        if self.on_break { self.rest } else { self.focus }
    }

    /// Let time pass. Returns whether focus has just turned into a break, or back.
    pub fn advance(&mut self, dt: Duration) -> bool {
        self.elapsed += dt;
        let over = self.elapsed >= self.length();
        if over {
            self.on_break = !self.on_break;
            self.elapsed = Duration::ZERO;
        }
        over
    }

    pub fn mood(&self) -> Mood {
        let t = self.elapsed.as_secs_f32() / self.length().as_secs_f32();
        if self.on_break {
            Mood::Break((0.5 + t).min(1.0))
        } else {
            Mood::Focus(((t - 1.0 + STIRRING) / STIRRING).clamp(0.0, 1.0) * 0.5)
        }
    }

    /// What to say when the present phase begins.
    pub fn cue(&self) -> String {
        let length = minutes(self.length().as_secs() / 60);
        if self.on_break {
            format!("Time to stretch! Take {length}.")
        } else {
            format!("Let's focus for {length}. I'll be quiet.")
        }
    }

    /// How long the present phase still lasts, rounded up.
    pub fn status(&self) -> String {
        let left = (self.length() - self.elapsed).as_secs_f32();
        let left = minutes((left / 60.0).ceil() as u64);
        if self.on_break { format!("{left} of break left.") } else { format!("{left} of focus left.") }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_is_calm_and_the_break_ever_livelier() {
        let mut p = Pomodoro::new(25, 5);
        let mut energies = Vec::new();
        for second in 1..=30 * 60 {
            assert_eq!(p.advance(Duration::from_secs(1)), second == 25 * 60 || second == 30 * 60);
            match p.mood() {
                Mood::Focus(e) if second < 30 * 60 => {
                    assert!(second < 25 * 60 && (e == 0.0 || second > 22 * 60));
                    energies.push(e);
                }
                Mood::Break(e) => {
                    assert!(second >= 25 * 60);
                    energies.push(e);
                }
                mood => assert_eq!((second, mood), (30 * 60, Mood::Focus(0.0))),
            }
        }
        assert!(energies.is_sorted());
        assert_eq!((energies[0], *energies.last().unwrap()), (0.0, 1.0));
    }

    #[test]
    fn tells_the_time() {
        let mut p = Pomodoro::new(2, 1);
        assert_eq!(p.cue(), "Let's focus for 2 minutes. I'll be quiet.");
        assert_eq!(p.status(), "2 minutes of focus left.");
        p.advance(Duration::from_secs(61));
        assert_eq!(p.status(), "1 minute of focus left.");
        assert!(p.advance(Duration::from_secs(59)));
        assert_eq!(p.cue(), "Time to stretch! Take 1 minute.");
        assert_eq!(p.status(), "1 minute of break left.");
    }
}
