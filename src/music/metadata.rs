//! What the mod knows about a track: title, composer, collection and source.

/// The soundtrack collection a track belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Collection {
    C418,
    Xbox360,
    /// Known music that is neither, such as newer Minecraft soundtracks.
    Other,
    /// Nothing says what this is; the player can classify it.
    Unclassified,
}

impl Collection {
    pub const ALL: [Self; 4] = [Self::C418, Self::Xbox360, Self::Other, Self::Unclassified];

    pub fn label(self) -> &'static str {
        match self {
            Self::C418 => "C418",
            Self::Xbox360 => "Xbox 360",
            Self::Other => "Other",
            Self::Unclassified => "Unknown",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::C418 => "c418",
            Self::Xbox360 => "xbox360",
            Self::Other => "other",
            Self::Unclassified => "unclassified",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.key() == key)
    }
}

/// Where a track comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// Minecraft's own file (a resource pack may still replace its audio).
    Vanilla,
    /// The pack the mod's import built from the player's files.
    Imported,
    /// A sound event another pack or mod declares, by namespace.
    Pack(String),
}

impl Source {
    pub fn label(&self) -> String {
        match self {
            Self::Vanilla => "Minecraft".to_owned(),
            Self::Imported => "Imported".to_owned(),
            Self::Pack(namespace) => format!("Pack: {namespace}"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Track {
    /// The sound event that plays exactly this track.
    pub id: String,
    pub title: String,
    pub composer: Option<String>,
    /// The collection detected from metadata; the player's choice overrides it.
    pub detected: Collection,
    pub source: Source,
    /// Music discs are off until the player turns them on.
    pub disc: bool,
}

impl Track {
    /// `Composer - Title`, or the title alone.
    pub fn display(&self) -> String {
        match &self.composer {
            Some(composer) => format!("{composer} - {}", self.title),
            None => self.title.clone(),
        }
    }
}

/// Splits vanilla's `Composer - Title` form.
pub fn split_label(label: &str) -> (Option<String>, String) {
    match label.split_once(" - ") {
        Some((composer, title)) if !composer.trim().is_empty() && !title.trim().is_empty() => {
            (Some(composer.trim().to_owned()), title.trim().to_owned())
        }
        _ => (None, label.trim().to_owned()),
    }
}

/// A readable title from an identifier path: `music.mini_game-2` is `Mini Game 2`.
pub fn prettify(path: &str) -> String {
    let path = path.strip_prefix("music.").unwrap_or(path);
    let words: Vec<String> = path
        .split(['.', '/', '_', '-'])
        .filter(|w| !w.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(chars).collect()
            })
        })
        .collect();
    words.join(" ")
}

/// The collection reliable metadata points to. A name that says Xbox 360 wins;
/// otherwise only an explicit C418 credit classifies a track.
pub fn detect(id: &str, composer: Option<&str>) -> Collection {
    let id = id.to_ascii_lowercase();
    if ["xbox360", "xbox_360", "x360"]
        .iter()
        .any(|m| id.contains(m))
    {
        Collection::Xbox360
    } else if composer.is_some_and(|c| c.trim().eq_ignore_ascii_case("c418")) {
        Collection::C418
    } else if composer.is_some() {
        Collection::Other
    } else {
        Collection::Unclassified
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_split_into_composer_and_title() {
        assert_eq!(
            split_label("C418 - Sweden"),
            (Some("C418".into()), "Sweden".into())
        );
        assert_eq!(split_label("Sweden"), (None, "Sweden".into()));
        assert_eq!(split_label(" - x"), (None, "- x".into()));
    }

    #[test]
    fn detection_needs_evidence() {
        assert_eq!(detect("a:music.x", Some("C418")), Collection::C418);
        assert_eq!(detect("a:music.x", Some("Lena Raine")), Collection::Other);
        assert_eq!(detect("a:music.x", None), Collection::Unclassified);
        assert_eq!(detect("xbox360:music.x", None), Collection::Xbox360);
        assert_eq!(
            detect("hsc_import:xbox360.a", Some("C418")),
            Collection::Xbox360
        );
    }

    #[test]
    fn paths_become_titles() {
        assert_eq!(prettify("music.mini_game-2"), "Mini Game 2");
    }
}
