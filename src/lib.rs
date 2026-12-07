//! Horizon Soundtrack Control.
//!
//! While a soundtrack profile is active the mod answers the `music` hook with
//! silence, so Horizon's own music manager picks nothing, and plays its own
//! choice on the Music channel. Each play has a `SoundRef`, which is how the
//! mod knows exactly what is playing and when it ended. `play_sound` refuses
//! every other sound on that channel.

#![deny(unsafe_code)]

mod commands;
mod config;
mod import;
mod music;
mod ui;

use commands::Command;
use config::{MAX_WEIGHT, Settings};
use mod_api::client::widgets::{TextField, WidgetId, Widgets};
use mod_api::{
    ClientHost, ClientResourcesReloadedEvent, ClientStoppingEvent, ClientTickPostEvent,
    CommandEvent, ConfigFileError, ConfigPath, Flow, Hooks, Identifier, KeyRegistration,
    LoopContext, MusicEvent, PackType, PlaySoundEvent, RegisterClientCommandsEvent, Registrar,
    RegistrationContext, RenderGuiPostEvent, ScreenCharTypedPreEvent, ScreenKeyPressedPreEvent,
    ScreenMouseButtonPressedPreEvent, ScreenMouseButtonReleasedPreEvent,
    ScreenMouseDraggedPreEvent, ScreenMouseScrolledPreEvent, ScreenRenderPostEvent, SoundPlay,
    SoundRef, SoundSource, SoundState, Text,
};
use music::manager::{Action, Context, Manager, Observed};
use music::metadata::{Collection, Track};
use music::profiles::{self, Frequency, Profile};
use music::registry::{Library, MOD_NAMESPACE, unlisted_files};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};
use ui::now_playing::Popup;
use ui::settings::{Filter, Layout, UiAction, View};

const OPEN_KEY: &str = "open";
const SKIP_KEY: &str = "skip";
/// Ticks `/music` keeps trying to open the screen while chat closes.
const OPEN_ATTEMPTS: u8 = 20;
/// Ticks between library scans while nothing was found.
const RESCAN_TICKS: u32 = 100;

/// The settings screen's own state.
struct Screen {
    search: Widgets,
    field: WidgetId,
    filter: Filter,
    page: usize,
    reset_armed: bool,
    /// The last layout drawn: input is routed against what the player sees.
    layout: Layout,
}

impl Default for Screen {
    fn default() -> Self {
        let mut search = Widgets::new();
        let mut field = TextField::new([0.0, 0.0, 100.0, 18.0], 64);
        field.suggestion = None;
        field.message = "Search".to_owned();
        let field = search.add_text_field(field);
        Self {
            search,
            field,
            filter: Filter::default(),
            page: 0,
            reset_armed: false,
            layout: Layout::default(),
        }
    }
}

struct State {
    settings: Settings,
    loaded: bool,
    dirty: bool,
    library: Library,
    stale: bool,
    rescan_in: u32,
    eligible: Vec<(String, u8)>,
    manager: Manager,
    sound: Option<SoundRef>,
    /// The mod is choosing the music (any profile but Vanilla).
    active: bool,
    /// Vanilla would play the menu music: the title screen.
    menu: bool,
    popup: Option<Popup>,
    announced: Option<String>,
    screen: Screen,
    /// Clicks from the screen's read-only input hooks, for the next tick.
    pending: Vec<UiAction>,
    open_attempts: u8,
    status: String,
    /// Tracks already reported as failing to start.
    failed: usize,
}

impl Default for State {
    fn default() -> Self {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64);
        Self {
            settings: Settings::default(),
            loaded: false,
            dirty: false,
            library: Library::default(),
            stale: true,
            rescan_in: 0,
            eligible: Vec::new(),
            manager: Manager::new(seed),
            sound: None,
            active: false,
            menu: true,
            popup: None,
            announced: None,
            screen: Screen::default(),
            pending: Vec::new(),
            open_attempts: 0,
            status: String::new(),
            failed: 0,
        }
    }
}

/// What the sound engine's hook needs, apart from `State` so it never waits on
/// the rest of the mod.
#[derive(Default)]
struct SoundGuard {
    active: bool,
    permitted: String,
}

#[derive(Default)]
struct SoundtrackControl {
    state: Mutex<State>,
    guard: Mutex<SoundGuard>,
}

/// A panic elsewhere must not disable the mod for the rest of the session.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl State {
    fn report(&mut self, message: String) {
        log::warn!("horizon_soundtrack: {message}");
        self.status = message;
    }

    fn load(&mut self, host: &dyn ClientHost) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        let path = match ConfigPath::new(config::FILE) {
            Ok(path) => path,
            Err(error) => return self.report(format!("settings path refused: {error:?}")),
        };
        match host.config_files().read(&path) {
            Ok(bytes) => match Settings::from_json(&bytes) {
                Ok(settings) => self.settings = settings,
                Err(error) => {
                    // Keep the player's file before a later save replaces it.
                    let kept = ConfigPath::new("horizon_soundtrack/settings.broken.json")
                        .and_then(|copy| host.config_files().write(&copy, &bytes));
                    let fate = match kept {
                        Ok(()) => "kept as settings.broken.json".to_owned(),
                        Err(e) => format!("could not be copied ({e:?})"),
                    };
                    self.report(format!("settings are unreadable ({error}); file {fate}"));
                }
            },
            Err(ConfigFileError::NotFound) => self.dirty = true,
            Err(error) => self.report(format!("could not read settings: {error:?}")),
        }
    }

    fn save(&mut self, host: &dyn ClientHost) {
        if !std::mem::take(&mut self.dirty) {
            return;
        }
        let result = ConfigPath::new(config::FILE).and_then(|path| {
            host.config_files()
                .write(&path, self.settings.to_json().as_bytes())
        });
        if let Err(error) = result {
            self.report(format!("could not save settings: {error:?}"));
        }
    }

    fn scan(&mut self, host: &dyn ClientHost) {
        if !self.stale && !self.library.tracks.is_empty() {
            return;
        }
        if !self.stale && self.rescan_in > 0 {
            self.rescan_in -= 1;
            return;
        }
        let events: Vec<String> = host
            .sound_events()
            .iter()
            .map(|id| id.to_string())
            .collect();
        self.library = Library::discover(&events, |key| host.translate(key));
        self.stale = false;
        self.rescan_in = RESCAN_TICKS;
        self.manager.forget_failures();
        self.refresh_eligible();
        if self.library.missing > 0 && !events.is_empty() {
            log::warn!(
                "horizon_soundtrack: {} vanilla tracks have no sound event",
                self.library.missing
            );
        }
    }

    fn refresh_eligible(&mut self) {
        self.eligible = profiles::eligible(&self.library, &self.settings);
    }

    /// Says once when a track keeps failing and is being left out.
    fn report_failures(&mut self) {
        let failed: Vec<&str> = self.manager.failed().collect();
        let count = failed.len();
        if count > self.failed {
            let names = failed.join(", ");
            self.report(format!("left out, would not start: {names}"));
        }
        self.failed = count;
    }

    /// Call after any change to the settings.
    fn changed(&mut self) {
        self.dirty = true;
        self.refresh_eligible();
    }

    fn playing(&self) -> Option<&Track> {
        if !self.active || !self.manager.heard() {
            return None;
        }
        self.manager.current().and_then(|id| self.library.get(id))
    }

    fn describe(&self) -> String {
        if self.settings.profile == Profile::Vanilla {
            return "Vanilla music is on; Horizon chooses the song.".to_owned();
        }
        match self.playing() {
            Some(track) => format!(
                "Now playing: {} [{} | {}]",
                track.display(),
                profiles::collection_of(track, &self.settings).label(),
                track.source.label()
            ),
            None if self.eligible.is_empty() => {
                format!("Silent: no track fits {}.", self.settings.profile.label())
            }
            None if self.settings.frequency == Frequency::Never => {
                "Music frequency is Never.".to_owned()
            }
            None => {
                let seconds = self.manager.wait() / 20;
                format!(
                    "Nothing playing; next song in {}:{:02}.",
                    seconds / 60,
                    seconds % 60
                )
            }
        }
    }

    fn set_profile(&mut self, profile: Profile) {
        self.settings.profile = profile;
        self.changed();
    }

    /// `Some(reason)` when there is nothing to skip.
    fn skip(&mut self, host: &dyn ClientHost) -> Option<&'static str> {
        if !self.active {
            return Some("Skip needs a soundtrack profile; Vanilla music is on.");
        }
        if self.settings.frequency == Frequency::Never {
            return Some("Music frequency is Never.");
        }
        if self.manager.skip() == Some(Action::Stop) {
            self.stop_sound(host);
        }
        None
    }

    fn stop_sound(&mut self, host: &dyn ClientHost) {
        // False only for a sound already over, which needs nothing.
        if let Some(sound) = self.sound.take() {
            sound.stop(host);
        }
    }

    fn import(&mut self, host: &dyn ClientHost) -> String {
        let referenced = match Identifier::parse("minecraft:sounds.json")
            .ok()
            .and_then(|id| host.resource(PackType::ClientResources, &id))
        {
            Some(bytes) => match unlisted_files(&bytes) {
                Ok(files) => files,
                Err(error) => {
                    self.report(format!("a pack's sounds.json is unreadable: {error}"));
                    Vec::new()
                }
            },
            None => Vec::new(),
        };
        let instance = host.instance_dir();
        match import::build(&instance, &referenced) {
            Ok(report) => {
                for skipped in &report.skipped {
                    log::warn!("horizon_soundtrack: import skipped {skipped}");
                }
                let total = report.copied + report.referenced;
                if total == 0 {
                    format!(
                        "No songs found. Put .ogg files in {}",
                        import::import_dir(&instance).join("xbox360").display()
                    )
                } else {
                    format!(
                        "Imported {total} songs ({} skipped). Enable or reload '{}' in Resource Packs.",
                        report.skipped.len(),
                        import::PACK_DIR
                    )
                }
            }
            Err(error) => {
                let message = format!("Import failed: {error}");
                log::warn!("horizon_soundtrack: {message}");
                message
            }
        }
    }

    fn apply(&mut self, host: &mut dyn ClientHost, action: UiAction) {
        if action != UiAction::Reset {
            self.screen.reset_armed = false;
        }
        match action {
            UiAction::CycleProfile => {
                self.set_profile(next(&Profile::ALL, self.settings.profile));
            }
            UiAction::CycleFrequency => {
                self.settings.frequency = next(&Frequency::ALL, self.settings.frequency);
                self.changed();
            }
            UiAction::ToggleNotifications => {
                self.settings.notifications = !self.settings.notifications;
                self.changed();
            }
            UiAction::Skip => {
                if let Some(reason) = self.skip(host) {
                    self.status = reason.to_owned();
                }
            }
            UiAction::DelayMin(by) => {
                let min = self.settings.delay_min.saturating_add_signed(by);
                self.settings.set_delay(min, self.settings.delay_max);
                self.changed();
            }
            UiAction::DelayMax(by) => {
                let max = self.settings.delay_max.saturating_add_signed(by);
                self.settings
                    .set_delay(self.settings.delay_min.min(max), max);
                self.changed();
            }
            UiAction::CycleFilter => {
                self.screen.filter = self.screen.filter.next();
                self.screen.page = 0;
            }
            UiAction::Toggle(id) => {
                if let Some(track) = self.library.get(&id) {
                    let on = !profiles::is_on(track, &self.settings);
                    let default = !track.disc;
                    let custom = self.settings.profile == Profile::Custom;
                    self.settings.edit(&id, |p| {
                        if custom {
                            p.custom = on;
                        } else {
                            p.enabled = (on != default).then_some(on);
                        }
                    });
                    self.changed();
                }
            }
            UiAction::Weight(id, by) => {
                if let Some(track) = self.library.get(&id) {
                    let weight = profiles::weight(track, &self.settings)
                        .saturating_add_signed(by as i8)
                        .min(MAX_WEIGHT);
                    self.settings.edit(&id, |p| {
                        p.weight = (weight != config::DEFAULT_WEIGHT).then_some(weight);
                    });
                    self.changed();
                }
            }
            UiAction::CycleCollection(id) => {
                if let Some(track) = self.library.get(&id) {
                    let chosen = next(
                        &Collection::ALL,
                        profiles::collection_of(track, &self.settings),
                    );
                    let detected = track.detected;
                    self.settings.edit(&id, |p| {
                        p.collection = (chosen != detected).then_some(chosen);
                    });
                    self.changed();
                }
            }
            UiAction::Play(id) => self.manager.request(&id),
            UiAction::Page(by) => {
                self.screen.page = self
                    .screen
                    .page
                    .saturating_add_signed(by as isize)
                    .min(self.screen.layout.pages.saturating_sub(1));
            }
            UiAction::Import => self.status = self.import(host),
            UiAction::Reset => {
                if self.screen.reset_armed {
                    self.settings = Settings::default();
                    self.screen.reset_armed = false;
                    self.status = "Settings reset to defaults.".to_owned();
                    self.changed();
                } else {
                    self.screen.reset_armed = true;
                    self.status = "Press again to reset every setting and track.".to_owned();
                }
            }
            UiAction::Done => host.mod_screen_close(MOD_NAMESPACE),
        }
    }
}

/// The value after `current`, wrapping.
fn next<T: Copy + PartialEq>(all: &[T], current: T) -> T {
    let at = all.iter().position(|v| *v == current).unwrap_or(0);
    all[(at + 1) % all.len()]
}

impl SoundtrackControl {
    fn ours(host: &dyn ClientHost) -> bool {
        host.mod_screen() == Some(MOD_NAMESPACE)
    }

    /// Runs `input` on the search field when the mod's screen is open.
    fn search_input(
        &self,
        host: &dyn ClientHost,
        input: impl FnOnce(&mut Widgets) -> bool,
    ) -> Flow {
        if !Self::ours(host) {
            return Flow::Continue;
        }
        let mut state = lock(&self.state);
        let before = search_text(&state.screen);
        let handled = input(&mut state.screen.search);
        if search_text(&state.screen) != before {
            state.screen.page = 0;
        }
        if handled {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    fn start(&self, host: &dyn ClientHost, id: String) -> Option<SoundRef> {
        lock(&self.guard).permitted.clone_from(&id);
        let mut sound = SoundPlay::ui(&id);
        sound.source = SoundSource::Music;
        host.play_local_sound(&sound, 0)
    }

    /// One tick of choosing and playing music.
    fn drive(&self, state: &mut State, host: &mut dyn ClientHost) {
        let wanted = state.settings.profile != Profile::Vanilla;
        if wanted != state.active {
            state.active = wanted;
            lock(&self.guard).active = wanted;
            if wanted {
                // Cuts off whatever Horizon's manager had playing. This is
                // queued before any play below, so it never stops ours.
                host.sound_source_stop(SoundSource::Music);
            } else {
                state.manager.reset();
                state.stop_sound(host);
                state.announced = None;
                state.popup = None;
            }
        }
        if !wanted || state.library.tracks.is_empty() {
            return;
        }
        let observed = match state.sound.and_then(|s| s.state(host)) {
            Some(SoundState::Playing) => Observed::Playing,
            Some(SoundState::Waiting) => Observed::Waiting,
            _ => Observed::Stopped,
        };
        let title = state
            .menu
            .then(|| profiles::on_title_screen(&state.eligible));
        let context = Context {
            eligible: title.as_deref().unwrap_or(&state.eligible),
            delay: profiles::delay_ticks(&state.settings, state.menu),
        };
        for action in state.manager.tick(observed, &context) {
            match action {
                Action::Stop => state.stop_sound(host),
                Action::Play(id) => state.sound = self.start(host, id),
            }
        }
        state.report_failures();
        let started = state.playing().map(|track| {
            (
                track.id.clone(),
                Popup {
                    title: track.title.clone(),
                    artist: track
                        .composer
                        .clone()
                        .unwrap_or_else(|| track.source.label()),
                    collection: profiles::collection_of(track, &state.settings),
                    since: host.millis(),
                },
            )
        });
        if let Some((id, popup)) = started
            && state.announced.as_deref() != Some(id.as_str())
        {
            state.announced = Some(id);
            state.popup = state.settings.notifications.then_some(popup);
        }
    }
}

fn search_text(screen: &Screen) -> String {
    screen
        .search
        .text_field(screen.field)
        .map(|f| f.value().to_owned())
        .unwrap_or_default()
}

fn tell(host: &mut dyn ClientHost, line: String) {
    if let Err(error) = host.chat_line(Text::literal(line)) {
        log::warn!("horizon_soundtrack: chat line refused: {error:?}");
    }
}

#[mod_api::horizon_mod]
impl Hooks for SoundtrackControl {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        r.register_key_mapping(
            KeyRegistration::new(OPEN_KEY, "key.keyboard.m").label("key.horizon_soundtrack.open"),
        );
        r.register_key_mapping(
            KeyRegistration::new(SKIP_KEY, "key.keyboard.unknown")
                .label("key.horizon_soundtrack.skip"),
        );
    }

    fn client_resources_reloaded(
        &self,
        _: &mut dyn ClientHost,
        _: &mut ClientResourcesReloadedEvent,
    ) {
        lock(&self.state).stale = true;
    }

    fn client_stopping(&self, host: &mut dyn ClientHost, _: &mut ClientStoppingEvent) {
        lock(&self.state).save(host);
    }

    fn music(&self, _: &dyn ClientHost, event: &mut MusicEvent<'_>) {
        let mut state = lock(&self.state);
        if let Some(music) = event.music.as_ref() {
            state.menu = music.sound == "minecraft:music.menu";
        }
        if state.settings.profile != Profile::Vanilla {
            *event.music = None;
            // A quiet biome must not turn our music down.
            event.volume = 1.0;
        }
    }

    fn play_sound(&self, _: &dyn LoopContext, event: &mut PlaySoundEvent<'_>) {
        let Some(sound) = event.sound.as_ref() else {
            return;
        };
        if sound.source != SoundSource::Music {
            return;
        }
        let guard = lock(&self.guard);
        if guard.active && sound.identifier != guard.permitted {
            *event.sound = None;
        }
    }

    // Settings are loaded here and not in `client_setup`: Horizon panics on a
    // config file call made during setup, and ticks only run after it.
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        let mut state = lock(&self.state);
        let state = &mut *state;
        state.load(host);
        state.scan(host);
        if host.consume_click(MOD_NAMESPACE, OPEN_KEY) {
            state.open_attempts = 1;
        }
        if host.consume_click(MOD_NAMESPACE, SKIP_KEY)
            && let Some(reason) = state.skip(host)
        {
            tell(host, reason.to_owned());
        }
        for action in std::mem::take(&mut state.pending) {
            state.apply(host, action);
        }
        if state.open_attempts > 0 {
            state.open_attempts -= 1;
            if host.mod_screen_open(MOD_NAMESPACE) {
                state.open_attempts = 0;
                state.screen = Screen::default();
            }
        }
        self.drive(state, host);
        state.save(host);
    }

    fn register_client_commands(
        &self,
        _: &mut dyn ClientHost,
        event: &mut RegisterClientCommandsEvent<'_>,
    ) {
        event
            .commands
            .extend(commands::USAGES.iter().map(|u| mod_api::Command::new(u)));
    }

    fn command(&self, host: &mut dyn ClientHost, event: &mut CommandEvent<'_>) -> Flow {
        let Some(command) = commands::parse(event.command) else {
            return Flow::Continue;
        };
        let mut state = lock(&self.state);
        state.load(host);
        match command {
            Command::Open => state.open_attempts = OPEN_ATTEMPTS,
            Command::Now => {
                let line = state.describe();
                tell(host, line);
            }
            Command::Skip => {
                let line = state.skip(host).unwrap_or("Skipping.");
                tell(host, line.to_owned());
            }
            Command::Profile(profile) => {
                state.set_profile(profile);
                state.save(host);
                let count = state.eligible.len();
                let line = if profile == Profile::Vanilla {
                    "Vanilla music restored.".to_owned()
                } else {
                    format!("Soundtrack: {} ({count} songs).", profile.label())
                };
                tell(host, line);
            }
            Command::Import => {
                let line = state.import(host);
                tell(host, line);
            }
            Command::Help => tell(
                host,
                "Usage: /music [now|skip|c418|xbox360|custom|off|import]".to_owned(),
            ),
        }
        Flow::Cancel
    }

    fn render_gui_post(&self, host: &dyn ClientHost, event: &mut RenderGuiPostEvent<'_>) {
        let state = lock(&self.state);
        if let Some(popup) = &state.popup {
            ui::draw_popup(&mut *event.draw, event.corners, popup, host.millis());
        }
    }

    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        if !Self::ours(host) {
            return;
        }
        let mut state = lock(&self.state);
        let search = search_text(&state.screen);
        let next_in =
            (state.active && state.manager.current().is_none() && !state.eligible.is_empty())
                .then(|| state.manager.wait() / 20);
        let layout = ui::settings::layout(&View {
            size: event.draw.size(),
            settings: &state.settings,
            library: &state.library,
            playing: state.playing(),
            next_in,
            filter: state.screen.filter,
            search: &search,
            page: state.screen.page,
            reset_armed: state.screen.reset_armed,
            status: &state.status,
        });
        ui::draw(&mut *event.draw, host, &layout, event.screen.mouse);
        let screen = &mut state.screen;
        screen.page = screen.page.min(layout.pages.saturating_sub(1));
        if let Some(field) = screen.search.text_field_mut(screen.field) {
            field.rect = layout.search;
            field.suggestion = field.value().is_empty().then(|| "Search songs".to_owned());
        }
        if let Err(error) = screen
            .search
            .draw(&mut *event.draw, host, event.screen.mouse)
        {
            log::warn!("horizon_soundtrack: search field not drawn: {error:?}");
        }
        screen.layout = layout;
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        if !Self::ours(host) {
            return Flow::Continue;
        }
        let (at, button, modifiers) = (event.screen.mouse, event.button, event.modifiers);
        let mut state = lock(&self.state);
        if let Some(action) = ui::click(host, &state.screen.layout, at, button, modifiers) {
            state.pending.push(action);
            return Flow::Cancel;
        }
        state
            .screen
            .search
            .mouse_pressed(host, at, button, modifiers);
        Flow::Cancel
    }

    fn screen_mouse_button_released_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonReleasedPreEvent<'_>,
    ) -> Flow {
        let button = event.button;
        self.search_input(host, |w| w.mouse_released(button).handled())
    }

    fn screen_mouse_dragged_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseDraggedPreEvent<'_>,
    ) -> Flow {
        let (at, button) = (event.screen.mouse, event.button);
        self.search_input(host, |w| w.mouse_dragged(host, at, button).handled())
    }

    fn screen_mouse_scrolled_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseScrolledPreEvent<'_>,
    ) -> Flow {
        if !Self::ours(host) {
            return Flow::Continue;
        }
        let by = if event.scroll[1] > 0.0 {
            -1
        } else if event.scroll[1] < 0.0 {
            1
        } else {
            return Flow::Continue;
        };
        lock(&self.state).pending.push(UiAction::Page(by));
        Flow::Cancel
    }

    fn screen_key_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenKeyPressedPreEvent<'_>,
    ) -> Flow {
        // Escape stays the game's, so it always closes the screen.
        if event.key == "key.keyboard.escape" {
            return Flow::Continue;
        }
        let (key, modifiers) = (event.key, event.modifiers);
        self.search_input(host, |w| w.key_pressed(host, key, modifiers).handled())
    }

    fn screen_char_typed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenCharTypedPreEvent<'_>,
    ) -> Flow {
        let c = event.c;
        self.search_input(host, |w| w.char_typed(host, c).handled())
    }
}
