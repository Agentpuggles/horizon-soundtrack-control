//! The track library, built from the sound events the client's resources have.

use super::metadata::{Source, Track, detect, prettify, split_label};
use super::vanilla::TRACKS;
use serde_json::Value;
use std::collections::BTreeSet;

pub const MOD_NAMESPACE: &str = "horizon_soundtrack";
/// The namespace of the pack the import builds.
pub const IMPORT_NAMESPACE: &str = "hsc_import";

/// Every track the mod can play right now.
#[derive(Clone, Debug, Default)]
pub struct Library {
    pub tracks: Vec<Track>,
    /// Vanilla tracks whose event the resources don't have.
    pub missing: usize,
}

impl Library {
    pub fn get(&self, id: &str) -> Option<&Track> {
        self.tracks.iter().find(|t| t.id == id)
    }

    /// Builds the library from every sound event id (`namespace:path`).
    /// `translate` answers the selected language's text for a key.
    pub fn discover(events: &[String], translate: impl Fn(&str) -> Option<String>) -> Self {
        let available: BTreeSet<&str> = events.iter().map(String::as_str).collect();
        let mut library = Self::default();
        for &(key, composer, title, disc) in TRACKS {
            let id = format!("{MOD_NAMESPACE}:t.{key}");
            if !available.contains(id.as_str()) {
                library.missing += 1;
                continue;
            }
            library.tracks.push(Track {
                detected: detect(&format!("minecraft:{key}"), Some(composer)),
                id,
                title: title.to_owned(),
                composer: Some(composer.to_owned()),
                source: Source::Vanilla,
                disc,
            });
        }
        for &id in &available {
            let Some((namespace, path)) = id.split_once(':') else {
                continue;
            };
            let source = match namespace {
                "minecraft" | MOD_NAMESPACE => continue,
                IMPORT_NAMESPACE => Source::Imported,
                other if is_music(other, path) => Source::Pack(other.to_owned()),
                _ => continue,
            };
            // The import writes `<namespace>.track.<path>`; a pack may name
            // its track under the path's own key, as vanilla does.
            let label = translate(&format!("{namespace}.track.{path}"))
                .or_else(|| translate(path))
                .unwrap_or_else(|| {
                    let name = if source == Source::Imported {
                        path.split_once('.').map_or(path, |(_, name)| name)
                    } else {
                        path
                    };
                    prettify(name)
                });
            let (composer, title) = split_label(&label);
            library.tracks.push(Track {
                detected: detect(id, composer.as_deref()),
                id: id.to_owned(),
                title,
                composer,
                source,
                disc: false,
            });
        }
        library
            .tracks
            .sort_by_cached_key(|t| (t.disc, t.display().to_lowercase()));
        library
    }
}

fn is_music(namespace: &str, path: &str) -> bool {
    path.starts_with("music.")
        || path.starts_with("music/")
        || path.starts_with("music_disc.")
        || ["music", "soundtrack", "xbox360"]
            .iter()
            .any(|m| namespace.contains(m))
}

/// Music files a `minecraft` `sounds.json` names that the vanilla catalog does
/// not have: tracks a resource pack added to a vanilla pool. Returns
/// `(file id, volume)`.
pub fn unlisted_files(sounds_json: &[u8]) -> Result<Vec<(String, f64)>, serde_json::Error> {
    let known: BTreeSet<String> = TRACKS
        .iter()
        .map(|(key, _, _, disc)| {
            let path = key.replace('.', "/");
            if *disc {
                format!("minecraft:{path}")
            } else {
                format!("minecraft:music/{path}")
            }
        })
        .collect();
    let json: Value = serde_json::from_slice(sounds_json)?;
    let mut found: Vec<(String, f64)> = Vec::new();
    for (event, body) in json.as_object().into_iter().flatten() {
        if !event.starts_with("music.") {
            continue;
        }
        for entry in body["sounds"].as_array().into_iter().flatten() {
            let (name, kind, volume) = match entry {
                Value::String(name) => (Some(name.as_str()), "file", 1.0),
                _ => (
                    entry["name"].as_str(),
                    entry["type"].as_str().unwrap_or("file"),
                    entry["volume"].as_f64().unwrap_or(1.0),
                ),
            };
            let Some(name) = name.filter(|_| kind == "file") else {
                continue;
            };
            let id = if name.contains(':') {
                name.to_owned()
            } else {
                format!("minecraft:{name}")
            };
            if !known.contains(&id) && !found.iter().any(|(f, _)| *f == id) {
                found.push((id, volume));
            }
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::metadata::Collection;

    fn all_vanilla() -> Vec<String> {
        TRACKS
            .iter()
            .map(|(key, ..)| format!("{MOD_NAMESPACE}:t.{key}"))
            .collect()
    }

    #[test]
    fn vanilla_tracks_are_classified_by_composer() {
        let library = Library::discover(&all_vanilla(), |_| None);
        assert_eq!(library.tracks.len(), TRACKS.len());
        assert_eq!(library.missing, 0);
        let get = |key: &str| library.get(&format!("{MOD_NAMESPACE}:t.{key}")).unwrap();
        assert_eq!(get("game.sweden").detected, Collection::C418);
        assert_eq!(get("game.deeper").detected, Collection::Other);
        assert!(get("records.cat").disc);
    }

    #[test]
    fn a_missing_event_is_counted_not_listed() {
        let mut events = all_vanilla();
        events.pop();
        let library = Library::discover(&events, |_| None);
        assert_eq!(library.missing, 1);
        assert_eq!(library.tracks.len(), TRACKS.len() - 1);
    }

    #[test]
    fn resource_pack_music_is_discovered() {
        let events: Vec<String> = [
            "hsc_import:xbox360.shop",
            "legacy:music.tutorial",
            "xbox360pack:title",
            "somemod:entity.pig.ambient",
            "minecraft:music.game",
        ]
        .map(String::from)
        .to_vec();
        let library = Library::discover(&events, |key| {
            (key == "hsc_import.track.xbox360.shop").then(|| "C418 - Shop".to_owned())
        });
        let ids: Vec<&str> = library.tracks.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids.len(), 3, "{ids:?}");
        let shop = library.get("hsc_import:xbox360.shop").unwrap();
        assert_eq!(shop.display(), "C418 - Shop");
        assert_eq!(shop.detected, Collection::Xbox360);
        assert_eq!(shop.source, Source::Imported);
        let tutorial = library.get("legacy:music.tutorial").unwrap();
        assert_eq!(tutorial.title, "Tutorial");
        assert_eq!(tutorial.detected, Collection::Unclassified);
    }

    #[test]
    fn files_a_pack_adds_to_vanilla_pools_are_found() {
        let json = br#"{"music.game": {"sounds": ["music/game/sweden",
            {"name": "music/xbox/new_one", "volume": 0.5},
            {"name": "music.creative", "type": "event"}]},
            "block.stone.break": {"sounds": ["dig/stone1"]}}"#;
        assert_eq!(
            unlisted_files(json).unwrap(),
            [("minecraft:music/xbox/new_one".to_owned(), 0.5)]
        );
        assert!(unlisted_files(b"{").is_err());
    }
}
