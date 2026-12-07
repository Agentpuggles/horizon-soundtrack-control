//! The popup shown when a new track starts, and the timing of the animations.

use crate::music::metadata::Collection;

/// How long the popup stays, in milliseconds.
const SHOWN: u64 = 5_000;
const SLIDE: u64 = 250;

pub const WIDTH: f32 = 180.0;
pub const HEIGHT: f32 = 40.0;

/// Frames of the spinning record in `textures/gui/disc.png`, each 32 pixels.
const DISC_FRAMES: u64 = 8;

#[derive(Clone, Debug)]
pub struct Popup {
    pub title: String,
    /// The composer, or where the track is from when none is known.
    pub artist: String,
    pub collection: Collection,
    /// `host.millis()` when it appeared.
    pub since: u64,
}

impl Popup {
    /// How far the popup is in, 0 to 1, or `None` once it is over.
    pub fn progress(&self, now: u64) -> Option<f32> {
        let age = now.saturating_sub(self.since);
        let left = SHOWN.checked_sub(age)?;
        Some((age.min(left).min(SLIDE) as f32) / SLIDE as f32)
    }
}

/// The record's frame at `now`.
pub fn disc_frame(now: u64) -> u64 {
    (now / 110) % DISC_FRAMES
}

/// How tall equaliser bar `index` is at `now`, from 0.2 to 1. It is decoration:
/// mods cannot read the audio itself.
pub fn bar_level(index: u32, now: u64) -> f32 {
    let speed = 0.006 + 0.0017 * f64::from(index % 3);
    let wave = (now as f64 * speed + f64::from(index) * 1.9).sin();
    (0.6 + 0.4 * wave) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slides_in_holds_and_leaves() {
        let popup = Popup {
            title: String::new(),
            artist: String::new(),
            collection: Collection::C418,
            since: 1_000,
        };
        assert_eq!(popup.progress(1_000), Some(0.0));
        assert_eq!(popup.progress(3_000), Some(1.0));
        assert_eq!(popup.progress(6_000), Some(0.0));
        assert_eq!(popup.progress(6_001), None);
    }

    #[test]
    fn animations_stay_in_range() {
        for now in (0..20_000).step_by(37) {
            assert!(disc_frame(now) < DISC_FRAMES);
            for bar in 0..6 {
                assert!((0.19..=1.01).contains(&bar_level(bar, now)));
            }
        }
    }
}
