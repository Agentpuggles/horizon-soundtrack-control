//! The player's choices and their JSON form in `config/horizon_soundtrack/`.

use crate::music::metadata::Collection;
use crate::music::profiles::{Frequency, Profile};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

pub const FILE: &str = "horizon_soundtrack/settings.json";
pub const DEFAULT_WEIGHT: u8 = 5;
pub const MAX_WEIGHT: u8 = 10;
pub const MAX_DELAY_SECONDS: u32 = 1200;

/// What the player changed about one track.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrackPrefs {
    /// On or off in the C418 profiles; `None` follows the default.
    pub enabled: Option<bool>,
    /// Picked for the Custom profile.
    pub custom: bool,
    pub weight: Option<u8>,
    pub collection: Option<Collection>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub profile: Profile,
    pub frequency: Frequency,
    /// The delay range of `Frequency::Custom`.
    pub delay_min: u32,
    pub delay_max: u32,
    pub notifications: bool,
    /// By sound event id. Ids of packs not loaded right now are kept.
    pub tracks: BTreeMap<String, TrackPrefs>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            profile: Profile::C418Xbox,
            frequency: Frequency::Vanilla,
            delay_min: 60,
            delay_max: 180,
            notifications: true,
            tracks: BTreeMap::new(),
        }
    }
}

impl Settings {
    pub fn prefs(&self, id: &str) -> TrackPrefs {
        self.tracks.get(id).cloned().unwrap_or_default()
    }

    /// Edits one track's preferences, dropping the entry once nothing differs.
    pub fn edit(&mut self, id: &str, change: impl FnOnce(&mut TrackPrefs)) {
        let mut prefs = self.prefs(id);
        change(&mut prefs);
        if prefs == TrackPrefs::default() {
            self.tracks.remove(id);
        } else {
            self.tracks.insert(id.to_owned(), prefs);
        }
    }

    pub fn set_delay(&mut self, min: u32, max: u32) {
        self.delay_min = min.min(MAX_DELAY_SECONDS);
        self.delay_max = max.min(MAX_DELAY_SECONDS).max(self.delay_min);
    }

    pub fn to_json(&self) -> String {
        let tracks: Map<String, Value> = self
            .tracks
            .iter()
            .map(|(id, p)| {
                let mut o = Map::new();
                if let Some(enabled) = p.enabled {
                    o.insert("enabled".into(), enabled.into());
                }
                if p.custom {
                    o.insert("custom".into(), true.into());
                }
                if let Some(weight) = p.weight {
                    o.insert("weight".into(), weight.into());
                }
                if let Some(collection) = p.collection {
                    o.insert("collection".into(), collection.key().into());
                }
                (id.clone(), o.into())
            })
            .collect();
        format!(
            "{:#}\n",
            json!({
                "version": 1,
                "profile": self.profile.key(),
                "frequency": self.frequency.key(),
                "delay_min_seconds": self.delay_min,
                "delay_max_seconds": self.delay_max,
                "notifications": self.notifications,
                "tracks": tracks,
            })
        )
    }

    /// Reads a settings file. A missing key keeps its default; a value of the
    /// wrong kind is an error, so a typo is reported and not silently dropped.
    pub fn from_json(bytes: &[u8]) -> Result<Self, String> {
        let json: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        let root = json.as_object().ok_or("the file is not a JSON object")?;
        let mut settings = Self::default();
        if let Some(v) = root.get("profile") {
            settings.profile = v
                .as_str()
                .and_then(Profile::from_key)
                .ok_or_else(|| format!("unknown profile {v}"))?;
        }
        if let Some(v) = root.get("frequency") {
            settings.frequency = v
                .as_str()
                .and_then(Frequency::from_key)
                .ok_or_else(|| format!("unknown frequency {v}"))?;
        }
        let number = |key: &str, fallback: u32| match root.get(key) {
            None => Ok(fallback),
            Some(v) => v
                .as_u64()
                .map(|n| n.min(u64::from(MAX_DELAY_SECONDS)) as u32)
                .ok_or_else(|| format!("{key} is not a whole number")),
        };
        settings.set_delay(
            number("delay_min_seconds", settings.delay_min)?,
            number("delay_max_seconds", settings.delay_max)?,
        );
        if let Some(v) = root.get("notifications") {
            settings.notifications = v.as_bool().ok_or("notifications is not true or false")?;
        }
        if let Some(v) = root.get("tracks") {
            let tracks = v.as_object().ok_or("tracks is not an object")?;
            for (id, o) in tracks {
                let o = o
                    .as_object()
                    .ok_or_else(|| format!("track {id} is not an object"))?;
                let bad = |key: &str| format!("track {id}: bad {key}");
                let mut prefs = TrackPrefs::default();
                if let Some(v) = o.get("enabled") {
                    prefs.enabled = Some(v.as_bool().ok_or_else(|| bad("enabled"))?);
                }
                if let Some(v) = o.get("custom") {
                    prefs.custom = v.as_bool().ok_or_else(|| bad("custom"))?;
                }
                if let Some(v) = o.get("weight") {
                    let weight = v.as_u64().ok_or_else(|| bad("weight"))?;
                    prefs.weight = Some(weight.min(u64::from(MAX_WEIGHT)) as u8);
                }
                if let Some(v) = o.get("collection") {
                    prefs.collection = Some(
                        v.as_str()
                            .and_then(Collection::from_key)
                            .ok_or_else(|| bad("collection"))?,
                    );
                }
                settings.tracks.insert(id.clone(), prefs);
            }
        }
        Ok(settings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_a_save_and_load() {
        let mut settings = Settings {
            profile: Profile::Custom,
            frequency: Frequency::Custom,
            notifications: false,
            ..Settings::default()
        };
        settings.set_delay(30, 90);
        settings.edit("a:music.x", |p| {
            *p = TrackPrefs {
                enabled: Some(false),
                custom: true,
                weight: Some(9),
                collection: Some(Collection::Xbox360),
            }
        });
        assert_eq!(
            Settings::from_json(settings.to_json().as_bytes()),
            Ok(settings)
        );
    }

    #[test]
    fn missing_keys_keep_defaults_and_bad_values_are_reported() {
        assert_eq!(Settings::from_json(b"{}"), Ok(Settings::default()));
        assert!(Settings::from_json(br#"{"profile":"c481"}"#).is_err());
        assert!(Settings::from_json(b"not json").is_err());
        assert!(Settings::from_json(br#"{"tracks":{"a":{"weight":"x"}}}"#).is_err());
    }

    #[test]
    fn undoing_a_change_removes_the_entry_and_delays_stay_ordered() {
        let mut settings = Settings::default();
        settings.edit("a", |p| p.custom = true);
        settings.edit("a", |p| p.custom = false);
        assert!(settings.tracks.is_empty());
        settings.set_delay(500, 10);
        assert_eq!((settings.delay_min, settings.delay_max), (500, 500));
    }
}
