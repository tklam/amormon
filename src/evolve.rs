//! Growing up: experience, and the flash of light that goes with a new form.

/// Points needed for the first evolution; each later one takes that much more again.
const FIRST: f32 = 40.0;
/// Seconds to fade to white, and again to fade back.
const FADE: f32 = 0.7;
/// Brightness steps in the fade.
pub const GLOW_STEPS: u8 = 6;

#[derive(Default)]
pub struct Growth {
    xp: f32,
    /// How often it has evolved so far.
    pub level: u32,
    /// Ready, and waiting for a quiet moment.
    pub due: bool,
    /// Seconds into the transformation, and whether the new form is out yet.
    flash: Option<(f32, bool)>,
}

impl Growth {
    /// Add experience; at the threshold the pet becomes due.
    pub fn gain(&mut self, xp: f32) {
        self.xp += xp;
        if self.xp >= FIRST * (self.level + 1) as f32 {
            self.due = true;
        }
    }

    pub fn busy(&self) -> bool {
        self.flash.is_some()
    }

    pub fn begin(&mut self) {
        self.due = false;
        self.flash = Some((0.0, false));
    }

    /// Advance the flash. True exactly once, at its brightest: time to swap forms.
    pub fn advance(&mut self, dt: f32) -> bool {
        let Some((t, swapped)) = &mut self.flash else { return false };
        *t += dt;
        if *t >= FADE && !*swapped {
            *swapped = true;
            self.level += 1;
            self.xp = 0.0;
            self.due = false;
            return true;
        }
        if *t >= 2.0 * FADE {
            self.flash = None;
        }
        false
    }

    /// 0 is normal, `GLOW_STEPS` is pure white.
    pub fn glow(&self) -> u8 {
        self.flash.map_or(0, |(t, _)| {
            let k = 1.0 - (t - FADE).abs() / FADE;
            (k.clamp(0.0, 1.0) * GLOW_STEPS as f32).round() as u8
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flash_swaps_once_at_full_brightness_and_ends() {
        let mut g = Growth::default();
        g.gain(FIRST);
        assert!(g.due);
        g.begin();
        let mut swaps = 0;
        for _ in 0..100 {
            if g.advance(0.033) {
                swaps += 1;
                assert_eq!(g.glow(), GLOW_STEPS);
            }
        }
        assert_eq!((swaps, g.level, g.busy(), g.glow(), g.due), (1, 1, false, 0, false));
        g.gain(FIRST);
        assert!(!g.due, "the second evolution takes longer");
        g.gain(FIRST);
        assert!(g.due);
    }
}
