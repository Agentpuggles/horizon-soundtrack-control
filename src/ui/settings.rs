//! The settings screen's layout. It turns state into rectangles, labels and the
//! action each button asks for; `ui` draws them and routes clicks.

use crate::config::{MAX_WEIGHT, Settings};
use crate::music::metadata::{Collection, Track};
use crate::music::profiles::{Frequency, Profile, collection_of, in_profile, is_on, weight};
use crate::music::registry::Library;

/// The mod's version, as `horizon-mod.toml` has it.
pub const VERSION: &str = "1.0.0";

pub const WHITE: u32 = 0xFFFF_FFFF;
pub const GREY: u32 = 0xFFA0_A0A0;
pub const ACCENT: u32 = 0xFFB9_9CFF;
pub const WARN: u32 = 0xFFFF_D070;

/// The colour that marks a collection.
pub fn colour(collection: Collection) -> u32 {
    match collection {
        Collection::C418 => 0xFF5F_D7C0,
        Collection::Xbox360 => 0xFF9B_E05A,
        Collection::Other => 0xFFE8_A860,
        Collection::Unclassified => 0xFF8A_8A9A,
    }
}

const BUTTON: f32 = 18.0;
const ROW: f32 = 20.0;
const GAP: f32 = 2.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    /// What the current profile can play.
    Playable,
    In(Collection),
}

impl Filter {
    pub fn next(self) -> Self {
        match self {
            Self::All => Self::Playable,
            Self::Playable => Self::In(Collection::C418),
            Self::In(Collection::C418) => Self::In(Collection::Xbox360),
            Self::In(Collection::Xbox360) => Self::In(Collection::Other),
            Self::In(Collection::Other) => Self::In(Collection::Unclassified),
            Self::In(Collection::Unclassified) => Self::All,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Playable => "Playable",
            Self::In(collection) => collection.label(),
        }
    }
}

/// What a button asks for. `Track` actions carry the sound event id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UiAction {
    CycleProfile,
    CycleFrequency,
    ToggleNotifications,
    Skip,
    DelayMin(i32),
    DelayMax(i32),
    CycleFilter,
    Toggle(String),
    Weight(String, i32),
    CycleCollection(String),
    Play(String),
    Page(i32),
    Import,
    Reset,
    Done,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Control {
    pub rect: [f32; 4],
    pub label: String,
    pub action: UiAction,
    pub active: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub at: [f32; 2],
    /// The text is cut to this many GUI pixels.
    pub width: f32,
    pub text: String,
    pub color: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub panel: [f32; 4],
    pub search: [f32; 4],
    /// Coloured rectangles behind everything else.
    pub fills: Vec<([f32; 4], u32)>,
    /// The small record in the header.
    pub logo: [f32; 4],
    /// The Now Playing record.
    pub record: [f32; 4],
    /// Present while a song plays: the record spins and the bars dance.
    pub equaliser: Option<[f32; 4]>,
    pub labels: Vec<Label>,
    pub controls: Vec<Control>,
    pub pages: usize,
}

/// What the screen shows.
pub struct View<'a> {
    pub size: [f32; 2],
    pub settings: &'a Settings,
    pub library: &'a Library,
    /// The track playing now.
    pub playing: Option<&'a Track>,
    /// Seconds until the next track, when one is scheduled.
    pub next_in: Option<u32>,
    pub filter: Filter,
    pub search: &'a str,
    pub page: usize,
    pub reset_armed: bool,
    pub status: &'a str,
}

/// The tracks the list shows, in library order.
pub fn listed<'a>(
    library: &'a Library,
    settings: &'a Settings,
    filter: Filter,
    search: &str,
) -> Vec<&'a Track> {
    let needle = search.trim().to_lowercase();
    library
        .tracks
        .iter()
        .filter(|t| match filter {
            Filter::All => true,
            Filter::Playable => {
                in_profile(t, settings) && is_on(t, settings) && weight(t, settings) > 0
            }
            Filter::In(collection) => collection_of(t, settings) == collection,
        })
        .filter(|t| {
            needle.is_empty()
                || t.display().to_lowercase().contains(&needle)
                || t.source.label().to_lowercase().contains(&needle)
        })
        .collect()
}

pub fn layout(view: &View<'_>) -> Layout {
    let [screen_w, screen_h] = view.size;
    let width = (screen_w - 8.0).clamp(0.0, 420.0);
    let left = ((screen_w - width) / 2.0).floor();
    let top = 4.0;
    let right = left + width - 4.0;
    let x = left + 4.0;
    let inner = width - 8.0;
    let mut out = Layout {
        panel: [left, top, width, screen_h - 8.0],
        ..Layout::default()
    };
    let settings = view.settings;
    let mut y = top + 4.0;

    out.logo = [x, y, 14.0, 14.0];
    let byline = format!("v{VERSION} by Agentpuggles");
    out.label(
        x + 18.0,
        y + 3.0,
        inner - 148.0,
        "Horizon Soundtrack Control",
        ACCENT,
    );
    out.label(right - 126.0, y + 3.0, 126.0, &byline, GREY);
    y += 17.0;

    // Now Playing.
    out.fills.push(([x, y, inner, 28.0], 0x6046_3080));
    out.record = [x + 4.0, y + 3.0, 22.0, 22.0];
    let text_x = x + 30.0;
    let now_width = inner - 30.0 - 68.0;
    match view.playing {
        Some(track) => {
            let collection = collection_of(track, settings);
            out.fills.push(([x, y, 2.0, 28.0], colour(collection)));
            out.label(text_x, y + 5.0, now_width, &track.display(), WHITE);
            let line = format!("{} | {}", collection.label(), track.source.label());
            out.label(text_x, y + 16.0, now_width, &line, colour(collection));
            out.equaliser = Some([right - 66.0, y + 6.0, 18.0, 16.0]);
        }
        None => {
            let line = if settings.profile == Profile::Vanilla {
                "Vanilla music: Horizon is choosing".to_owned()
            } else if settings.frequency == Frequency::Never {
                "Music is off (frequency: Never)".to_owned()
            } else if let Some(seconds) = view.next_in {
                format!("Next song in {}:{:02}", seconds / 60, seconds % 60)
            } else {
                "Nothing eligible: silence".to_owned()
            };
            out.label(text_x, y + 5.0, now_width, "Nothing playing", WHITE);
            out.label(text_x, y + 16.0, now_width, &line, GREY);
        }
    }
    let can_skip = settings.profile != Profile::Vanilla && settings.frequency != Frequency::Never;
    out.button(
        right - 42.0,
        y + 5.0,
        40.0,
        "Skip",
        UiAction::Skip,
        can_skip,
    );
    y += 30.0;

    // Profile, frequency, notifications.
    let third = ((inner - 2.0 * GAP) / 3.0).floor();
    out.button(
        x,
        y,
        third,
        settings.profile.label(),
        UiAction::CycleProfile,
        true,
    );
    out.button(
        x + third + GAP,
        y,
        third,
        &format!("Plays: {}", settings.frequency.label()),
        UiAction::CycleFrequency,
        true,
    );
    out.button(
        x + 2.0 * (third + GAP),
        y,
        third,
        if settings.notifications {
            "Popup: On"
        } else {
            "Popup: Off"
        },
        UiAction::ToggleNotifications,
        true,
    );
    y += BUTTON + GAP;

    if settings.frequency == Frequency::Custom {
        let half = (inner / 2.0).floor();
        for (start, name, seconds, action) in [
            (
                x,
                "Min wait",
                settings.delay_min,
                UiAction::DelayMin as fn(i32) -> UiAction,
            ),
            (x + half, "Max wait", settings.delay_max, UiAction::DelayMax),
        ] {
            out.button(start, y, BUTTON, "-", action(-10), seconds > 0);
            out.label(
                start + BUTTON + 4.0,
                y + 5.0,
                half - 2.0 * BUTTON - 10.0,
                &format!("{name}: {seconds}s"),
                WHITE,
            );
            out.button(
                start + half - BUTTON - 4.0,
                y,
                BUTTON,
                "+",
                action(10),
                true,
            );
        }
        y += BUTTON + GAP;
    }

    // Search and filter.
    let filter_width = 90.0_f32.min(inner / 3.0);
    out.search = [x, y, inner - filter_width - GAP, BUTTON];
    out.button(
        right - filter_width,
        y,
        filter_width,
        &format!("Show: {}", view.filter.label()),
        UiAction::CycleFilter,
        true,
    );
    y += BUTTON + GAP + 1.0;

    // On, -, weight, +, collection, play.
    let buttons = 24.0 + 14.0 + 14.0 + 14.0 + 52.0 + 28.0 + 5.0 * GAP;
    let columns = right - buttons;
    out.label(x + 6.0, y, 60.0, "Song", GREY);
    out.label(columns + 33.0, y, 36.0, "Weight", GREY);
    out.label(columns + 74.0, y, 52.0, "Collection", GREY);
    y += 10.0;

    // The track list, between here and the two footer lines.
    let footer = screen_h - 8.0 - BUTTON - 2.0;
    let status_y = footer - 10.0;
    let per_page = (((status_y - y) / ROW).floor()).max(1.0) as usize;
    let tracks = listed(view.library, settings, view.filter, view.search);
    out.pages = tracks.len().div_ceil(per_page).max(1);
    let page = view.page.min(out.pages - 1);

    let name_width = (inner - buttons - 10.0).max(0.0);
    for (row, track) in tracks
        .iter()
        .skip(page * per_page)
        .take(per_page)
        .enumerate()
    {
        let playable = in_profile(track, settings);
        let on = is_on(track, settings);
        let current = view.playing.is_some_and(|p| p.id == track.id);
        if current {
            out.fills.push(([x, y, inner, BUTTON], 0x70B9_9CFF));
        } else if row % 2 == 0 {
            out.fills.push(([x, y, inner, BUTTON], 0x18FF_FFFF));
        }
        let collection = collection_of(track, settings);
        out.fills.push(([x, y, 2.0, BUTTON], colour(collection)));
        let color = if current {
            ACCENT
        } else if playable && on {
            WHITE
        } else {
            GREY
        };
        out.label(x + 6.0, y + 5.0, name_width, &track.display(), color);
        let mut at = columns;
        let id = &track.id;
        out.button(
            at,
            y,
            24.0,
            if on { "On" } else { "Off" },
            UiAction::Toggle(id.clone()),
            settings.profile != Profile::Vanilla,
        );
        at += 24.0 + GAP;
        let w = weight(track, settings);
        out.button(at, y, 14.0, "-", UiAction::Weight(id.clone(), -1), w > 0);
        at += 14.0 + GAP;
        out.label(at + 3.0, y + 5.0, 14.0, &w.to_string(), WHITE);
        at += 14.0 + GAP;
        out.button(
            at,
            y,
            14.0,
            "+",
            UiAction::Weight(id.clone(), 1),
            w < MAX_WEIGHT,
        );
        at += 14.0 + GAP;
        out.button(
            at,
            y,
            52.0,
            collection_of(track, settings).label(),
            UiAction::CycleCollection(id.clone()),
            true,
        );
        at += 52.0 + GAP;
        out.button(
            at,
            y,
            28.0,
            "Play",
            UiAction::Play(id.clone()),
            can_skip && playable && on && w > 0,
        );
        y += ROW;
    }
    if tracks.is_empty() {
        out.label(x, y + 5.0, inner, "No tracks match.", GREY);
    }

    out.label(x, status_y, inner, view.status, WARN);

    let mut at = x;
    out.button(at, footer, 18.0, "<", UiAction::Page(-1), page > 0);
    at += 18.0 + GAP;
    out.label(
        at + 2.0,
        footer + 5.0,
        40.0,
        &format!("{}/{}", page + 1, out.pages),
        GREY,
    );
    at += 40.0 + GAP;
    out.button(
        at,
        footer,
        18.0,
        ">",
        UiAction::Page(1),
        page + 1 < out.pages,
    );
    let wide = 62.0;
    out.button(right - wide, footer, wide, "Done", UiAction::Done, true);
    out.button(
        right - 2.0 * wide - GAP,
        footer,
        wide,
        if view.reset_armed {
            "Confirm?"
        } else {
            "Reset"
        },
        UiAction::Reset,
        true,
    );
    out.button(
        right - 3.0 * wide - 2.0 * GAP,
        footer,
        wide,
        "Import",
        UiAction::Import,
        true,
    );
    out
}

impl Layout {
    fn label(&mut self, x: f32, y: f32, width: f32, text: &str, color: u32) {
        self.labels.push(Label {
            at: [x, y],
            width,
            text: text.to_owned(),
            color,
        });
    }

    fn button(&mut self, x: f32, y: f32, width: f32, label: &str, action: UiAction, active: bool) {
        self.controls.push(Control {
            rect: [x, y, width, BUTTON],
            label: label.to_owned(),
            action,
            active,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::registry::MOD_NAMESPACE;
    use crate::music::vanilla::TRACKS;

    fn library() -> Library {
        let events: Vec<String> = TRACKS
            .iter()
            .map(|(key, ..)| format!("{MOD_NAMESPACE}:t.{key}"))
            .collect();
        Library::discover(&events, |_| None)
    }

    fn view<'a>(size: [f32; 2], settings: &'a Settings, library: &'a Library) -> View<'a> {
        View {
            size,
            settings,
            library,
            playing: library.tracks.first(),
            next_in: None,
            filter: Filter::All,
            search: "",
            page: 0,
            reset_armed: false,
            status: "",
        }
    }

    fn overlap(a: [f32; 4], b: [f32; 4]) -> bool {
        a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
    }

    #[test]
    fn controls_fit_and_never_overlap_on_small_and_large_screens() {
        let library = library();
        let settings = Settings {
            frequency: Frequency::Custom,
            ..Settings::default()
        };
        for size in [[320.0, 240.0], [427.0, 240.0], [960.0, 540.0]] {
            let layout = layout(&view(size, &settings, &library));
            let mut rects: Vec<[f32; 4]> = layout.controls.iter().map(|c| c.rect).collect();
            rects.push(layout.search);
            for (i, a) in rects.iter().enumerate() {
                assert!(a[0] >= 0.0 && a[0] + a[2] <= size[0], "{size:?} {a:?}");
                assert!(a[1] >= 0.0 && a[1] + a[3] <= size[1], "{size:?} {a:?}");
                for b in &rects[i + 1..] {
                    assert!(!overlap(*a, *b), "{size:?}: {a:?} overlaps {b:?}");
                }
            }
        }
    }

    #[test]
    fn the_shown_version_is_the_manifests() {
        let manifest = include_str!("../../horizon-mod.toml");
        assert!(manifest.contains(&format!("version = \"{VERSION}\"")));
        assert!(manifest.contains("authors = [\"Agentpuggles\"]"));
    }

    #[test]
    fn search_and_filters_narrow_the_list() {
        let library = library();
        let settings = Settings::default();
        let found = listed(&library, &settings, Filter::All, "SWEDEN");
        assert_eq!(found.len(), 1);
        let playable = listed(&library, &settings, Filter::Playable, "");
        assert!(
            playable
                .iter()
                .all(|t| t.composer.as_deref() == Some("C418") && !t.disc)
        );
        assert!(listed(&library, &settings, Filter::In(Collection::Xbox360), "").is_empty());
    }

    #[test]
    fn excluded_tracks_cannot_be_played_from_the_list() {
        let library = library();
        let settings = Settings::default();
        let mut view = view([427.0, 240.0], &settings, &library);
        view.search = "Deeper";
        let layout = layout(&view);
        let play = layout
            .controls
            .iter()
            .find(|c| matches!(c.action, UiAction::Play(_)))
            .unwrap();
        assert!(!play.active);
    }
}
