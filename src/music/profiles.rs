//! Which tracks a profile allows, and how long to wait between them.

use super::metadata::{Collection, Track};
use super::registry::{Library, MOD_NAMESPACE};
use crate::config::{DEFAULT_WEIGHT, Settings};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    C418Only,
    C418Xbox,
    Custom,
    /// The mod leaves Horizon's music alone.
    Vanilla,
}

impl Profile {
    pub const ALL: [Self; 4] = [Self::C418Only, Self::C418Xbox, Self::Custom, Self::Vanilla];

    pub fn label(self) -> &'static str {
        match self {
            Self::C418Only => "C418 Only",
            Self::C418Xbox => "C418 + Xbox 360",
            Self::Custom => "Custom",
            Self::Vanilla => "Vanilla",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::C418Only => "c418",
            Self::C418Xbox => "c418_xbox360",
            Self::Custom => "custom",
            Self::Vanilla => "vanilla",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.key() == key)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frequency {
    Never,
    Vanilla,
    Often,
    Nonstop,
    Custom,
}

impl Frequency {
    pub const ALL: [Self; 5] = [
        Self::Never,
        Self::Vanilla,
        Self::Often,
        Self::Nonstop,
        Self::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Never => "Never",
            Self::Vanilla => "Vanilla",
            Self::Often => "Often",
            Self::Nonstop => "Nonstop",
            Self::Custom => "Custom",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Never => "never",
            Self::Vanilla => "vanilla",
            Self::Often => "often",
            Self::Nonstop => "nonstop",
            Self::Custom => "custom",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.key() == key)
    }
}

/// The ticks to wait between tracks, `(min, max)`; `None` plays nothing.
/// `menu` is the title screen, where Vanilla keeps the menu music's short wait.
pub fn delay_ticks(settings: &Settings, menu: bool) -> Option<(u32, u32)> {
    match settings.frequency {
        Frequency::Never => None,
        Frequency::Vanilla if menu => Some((20, 600)),
        Frequency::Vanilla => Some((12_000, 24_000)),
        Frequency::Often => Some((1_200, 3_600)),
        Frequency::Nonstop => Some((20, 20)),
        Frequency::Custom => Some((settings.delay_min * 20, settings.delay_max * 20)),
    }
}

pub fn collection_of(track: &Track, settings: &Settings) -> Collection {
    settings
        .tracks
        .get(&track.id)
        .and_then(|p| p.collection)
        .unwrap_or(track.detected)
}

/// Whether the track's On/Off switch is on under the current profile.
pub fn is_on(track: &Track, settings: &Settings) -> bool {
    let prefs = settings.tracks.get(&track.id);
    if settings.profile == Profile::Custom {
        prefs.is_some_and(|p| p.custom)
    } else {
        prefs.and_then(|p| p.enabled).unwrap_or(!track.disc)
    }
}

/// Whether the profile's collections take the track at all.
pub fn in_profile(track: &Track, settings: &Settings) -> bool {
    let collection = collection_of(track, settings);
    match settings.profile {
        Profile::C418Only => collection == Collection::C418,
        Profile::C418Xbox => matches!(collection, Collection::C418 | Collection::Xbox360),
        Profile::Custom => true,
        Profile::Vanilla => false,
    }
}

pub fn weight(track: &Track, settings: &Settings) -> u8 {
    settings
        .tracks
        .get(&track.id)
        .and_then(|p| p.weight)
        .unwrap_or(DEFAULT_WEIGHT)
}

/// Every track the mod may pick, with its weight. Empty means silence.
pub fn eligible(library: &Library, settings: &Settings) -> Vec<(String, u8)> {
    library
        .tracks
        .iter()
        .filter(|t| in_profile(t, settings) && is_on(t, settings))
        .map(|t| (t.id.clone(), weight(t, settings)))
        .filter(|(_, w)| *w > 0)
        .collect()
}

/// What may play on the title screen: the menu songs among `eligible`, or all of
/// it when the profile allows none of them.
pub fn on_title_screen(eligible: &[(String, u8)]) -> Vec<(String, u8)> {
    let prefix = format!("{MOD_NAMESPACE}:t.menu.");
    let menu: Vec<(String, u8)> = eligible
        .iter()
        .filter(|(id, _)| id.starts_with(&prefix))
        .cloned()
        .collect();
    if menu.is_empty() {
        eligible.to_vec()
    } else {
        menu
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::metadata::Source;

    fn track(id: &str, detected: Collection) -> Track {
        Track {
            id: id.into(),
            title: id.into(),
            composer: None,
            detected,
            source: Source::Vanilla,
            disc: false,
        }
    }

    fn library() -> Library {
        let mut disc = track("disc", Collection::C418);
        disc.disc = true;
        Library {
            tracks: vec![
                track("c418", Collection::C418),
                track("x360", Collection::Xbox360),
                track("new", Collection::Other),
                track("unknown", Collection::Unclassified),
                disc,
            ],
            missing: 0,
        }
    }

    fn ids(settings: &Settings) -> Vec<String> {
        eligible(&library(), settings)
            .into_iter()
            .map(|(id, _)| id)
            .collect()
    }

    fn with(profile: Profile) -> Settings {
        Settings {
            profile,
            ..Settings::default()
        }
    }

    #[test]
    fn c418_only_takes_only_c418() {
        assert_eq!(ids(&with(Profile::C418Only)), ["c418"]);
    }

    #[test]
    fn c418_and_xbox_excludes_everything_else() {
        assert_eq!(ids(&with(Profile::C418Xbox)), ["c418", "x360"]);
    }

    #[test]
    fn switching_profiles_and_vanilla() {
        let mut settings = with(Profile::C418Xbox);
        settings.profile = Profile::Vanilla;
        assert!(ids(&settings).is_empty());
        settings.profile = Profile::C418Only;
        assert_eq!(ids(&settings), ["c418"]);
    }

    #[test]
    fn custom_plays_only_what_was_picked() {
        let mut settings = with(Profile::Custom);
        assert!(ids(&settings).is_empty(), "silence, not a fallback");
        settings.edit("new", |p| p.custom = true);
        settings.edit("gone", |p| p.custom = true);
        assert_eq!(ids(&settings), ["new"]);
    }

    #[test]
    fn classification_switches_and_weights_apply() {
        let mut settings = with(Profile::C418Xbox);
        settings.edit("unknown", |p| p.collection = Some(Collection::Xbox360));
        settings.edit("c418", |p| p.enabled = Some(false));
        settings.edit("x360", |p| p.weight = Some(0));
        settings.edit("disc", |p| p.enabled = Some(true));
        assert_eq!(ids(&settings), ["unknown", "disc"]);
    }

    #[test]
    fn the_title_screen_prefers_allowed_menu_songs() {
        let menu = (format!("{MOD_NAMESPACE}:t.menu.mutation"), 5);
        let game = (format!("{MOD_NAMESPACE}:t.game.sweden"), 5);
        let both = [game.clone(), menu.clone()];
        assert_eq!(on_title_screen(&both), [menu]);
        assert_eq!(on_title_screen(&both[..1]), [game], "none allowed");
        assert!(on_title_screen(&[]).is_empty());
    }

    #[test]
    fn all_off_means_silence() {
        let mut settings = with(Profile::C418Only);
        settings.edit("c418", |p| p.enabled = Some(false));
        assert!(ids(&settings).is_empty());
    }
}
