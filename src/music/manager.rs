//! The playback state machine: when to start, stop and replace tracks. It
//! knows nothing of the game; the hooks feed it what the sound engine says and
//! carry out what it answers.

use super::selector::{History, Rng, pick};
use std::collections::HashMap;

/// The wait before the first track, vanilla's `MusicManager` start value.
const FIRST_WAIT: u32 = 100;
/// The wait after a skip or a profile change cut a track off.
const REPLACE_WAIT: u32 = 10;
/// A track that never got to playing and ended this soon failed.
const FAILED_WITHIN: u32 = 40;
/// The longest a track may sit queued.
const START_TIMEOUT: u32 = 200;
/// The wait after a failure.
const RETRY_WAIT: u32 = 200;
/// Failures after which a track is left out until resources reload.
const MAX_FAILURES: u8 = 3;

/// What the sound engine says of the track the manager asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Observed {
    Waiting,
    Playing,
    Stopped,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Stop the track asked for last.
    Stop,
    Play(String),
}

/// What changes what the manager does this tick.
pub struct Context<'a> {
    /// `(track id, weight)` of everything allowed now.
    pub eligible: &'a [(String, u8)],
    /// Ticks between tracks; `None` for never.
    pub delay: Option<(u32, u32)>,
}

#[derive(Clone, Debug)]
struct Current {
    id: String,
    age: u32,
    heard: bool,
}

#[derive(Debug)]
pub struct Manager {
    rng: Rng,
    history: History,
    current: Option<Current>,
    wait: u32,
    failures: HashMap<String, u8>,
    /// Asked for by the player: plays next.
    requested: Option<String>,
}

impl Manager {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            history: History::default(),
            current: None,
            wait: FIRST_WAIT,
            failures: HashMap::new(),
            requested: None,
        }
    }

    /// The track playing or about to.
    pub fn current(&self) -> Option<&str> {
        self.current.as_ref().map(|c| c.id.as_str())
    }

    /// True once the engine reported the current track playing.
    pub fn heard(&self) -> bool {
        self.current.as_ref().is_some_and(|c| c.heard)
    }

    /// Ticks until the next track, while none plays.
    pub fn wait(&self) -> u32 {
        self.wait
    }

    /// Tracks that failed to start too often.
    pub fn failed(&self) -> impl Iterator<Item = &str> {
        self.failures
            .iter()
            .filter(|(_, n)| **n >= MAX_FAILURES)
            .map(|(id, _)| id.as_str())
    }

    pub fn forget_failures(&mut self) {
        self.failures.clear();
    }

    /// Cuts off the current track (or the wait) and moves on.
    pub fn skip(&mut self) -> Option<Action> {
        self.wait = REPLACE_WAIT;
        self.requested = None;
        let current = self.current.take()?;
        self.history.remember(&current.id);
        Some(Action::Stop)
    }

    /// Plays `id` now, if the profile allows it by the next tick.
    pub fn request(&mut self, id: &str) {
        self.requested = Some(id.to_owned());
        self.failures.remove(id);
    }

    /// Forgets the current track without asking for a stop, for when the mod
    /// hands the music back to the game.
    pub fn reset(&mut self) -> Option<Action> {
        self.requested = None;
        self.wait = FIRST_WAIT;
        self.current.take().map(|_| Action::Stop)
    }

    pub fn tick(&mut self, observed: Observed, context: &Context<'_>) -> Vec<Action> {
        let mut actions = Vec::new();
        let Some((min, max)) = context.delay else {
            self.requested = None;
            self.wait = FIRST_WAIT;
            if self.current.take().is_some() {
                actions.push(Action::Stop);
            }
            return actions;
        };
        let allowed = |id: &str| context.eligible.iter().any(|(e, _)| e == id);

        let requested = self.requested.take().filter(|id| allowed(id));
        if let Some(id) = requested {
            if self.current.take().is_some() {
                actions.push(Action::Stop);
            }
            actions.push(self.start(id));
            return actions;
        }

        if let Some(current) = &mut self.current {
            current.age += 1;
            if !allowed(&current.id) {
                self.current = None;
                self.wait = REPLACE_WAIT;
                actions.push(Action::Stop);
                return actions;
            }
            match observed {
                Observed::Playing => {
                    if !current.heard {
                        current.heard = true;
                        self.failures.remove(&current.id);
                    }
                }
                Observed::Waiting if !current.heard && current.age > START_TIMEOUT => {
                    self.fail();
                    actions.push(Action::Stop);
                }
                Observed::Waiting => {}
                Observed::Stopped if !current.heard && current.age <= FAILED_WITHIN => {
                    self.fail();
                }
                Observed::Stopped => {
                    self.current = None;
                    self.wait = self.rng.range(min, max);
                }
            }
            return actions;
        }

        // A shorter frequency chosen mid-wait applies at once.
        self.wait = self.wait.min(max);
        if self.wait > 0 {
            self.wait -= 1;
            return actions;
        }
        let candidates: Vec<(String, u8)> = context
            .eligible
            .iter()
            .filter(|(id, _)| self.failures.get(id).is_none_or(|n| *n < MAX_FAILURES))
            .cloned()
            .collect();
        match pick(&candidates, &self.history, &mut self.rng).map(str::to_owned) {
            Some(id) => actions.push(self.start(id)),
            // Nothing allowed: silence, and look again later.
            None => self.wait = RETRY_WAIT.min(max),
        }
        actions
    }

    fn start(&mut self, id: String) -> Action {
        self.history.remember(&id);
        self.current = Some(Current {
            id: id.clone(),
            age: 0,
            heard: false,
        });
        Action::Play(id)
    }

    fn fail(&mut self) {
        if let Some(current) = self.current.take() {
            let count = self.failures.entry(current.id).or_default();
            *count = count.saturating_add(1);
            self.wait = RETRY_WAIT;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(ids: &[&str]) -> Vec<(String, u8)> {
        ids.iter().map(|i| ((*i).to_owned(), 5)).collect()
    }

    /// Ticks with nothing playing until a track starts.
    fn run_to_play(manager: &mut Manager, context: &Context<'_>) -> Option<(u32, String)> {
        for tick in 0..100_000 {
            for action in manager.tick(Observed::Stopped, context) {
                if let Action::Play(id) = action {
                    return Some((tick, id));
                }
            }
        }
        None
    }

    #[test]
    fn plays_after_the_first_wait_then_waits_the_delay() {
        let eligible = list(&["a", "b"]);
        let context = Context {
            eligible: &eligible,
            delay: Some((300, 300)),
        };
        let mut manager = Manager::new(1);
        let (tick, first) = run_to_play(&mut manager, &context).unwrap();
        assert_eq!(tick, FIRST_WAIT);
        manager.tick(Observed::Playing, &context);
        manager.tick(Observed::Stopped, &context);
        assert_eq!(manager.current(), None);
        let (tick, second) = run_to_play(&mut manager, &context).unwrap();
        assert_eq!(tick, 300);
        assert_ne!(first, second);
    }

    #[test]
    fn never_stops_and_stays_quiet() {
        let eligible = list(&["a"]);
        let mut manager = Manager::new(1);
        let on = Context {
            eligible: &eligible,
            delay: Some((0, 0)),
        };
        run_to_play(&mut manager, &on).unwrap();
        let never = Context {
            eligible: &eligible,
            delay: None,
        };
        assert_eq!(manager.tick(Observed::Playing, &never), [Action::Stop]);
        assert!(run_to_play(&mut manager, &never).is_none());
    }

    #[test]
    fn an_empty_list_is_silence() {
        let context = Context {
            eligible: &[],
            delay: Some((0, 0)),
        };
        assert!(run_to_play(&mut Manager::new(1), &context).is_none());
    }

    #[test]
    fn a_track_the_profile_drops_is_stopped_and_replaced() {
        let both = list(&["old", "new"]);
        let mut manager = Manager::new(1);
        let context = Context {
            eligible: &both[..1],
            delay: Some((12_000, 24_000)),
        };
        run_to_play(&mut manager, &context).unwrap();
        manager.tick(Observed::Playing, &context);
        let changed = Context {
            eligible: &both[1..],
            delay: Some((12_000, 24_000)),
        };
        assert_eq!(manager.tick(Observed::Playing, &changed), [Action::Stop]);
        let (tick, id) = run_to_play(&mut manager, &changed).unwrap();
        assert_eq!((tick, id.as_str()), (REPLACE_WAIT, "new"));
    }

    #[test]
    fn skip_moves_to_another_track_quickly() {
        let eligible = list(&["a", "b"]);
        let context = Context {
            eligible: &eligible,
            delay: Some((12_000, 24_000)),
        };
        let mut manager = Manager::new(1);
        let (_, first) = run_to_play(&mut manager, &context).unwrap();
        assert_eq!(manager.skip(), Some(Action::Stop));
        let (tick, second) = run_to_play(&mut manager, &context).unwrap();
        assert_eq!(tick, REPLACE_WAIT);
        assert_ne!(first, second);
    }

    #[test]
    fn a_request_plays_only_if_allowed() {
        let eligible = list(&["a"]);
        let context = Context {
            eligible: &eligible,
            delay: Some((12_000, 24_000)),
        };
        let mut manager = Manager::new(1);
        manager.request("excluded");
        assert!(manager.tick(Observed::Stopped, &context).is_empty());
        manager.request("a");
        assert_eq!(
            manager.tick(Observed::Stopped, &context),
            [Action::Play("a".into())]
        );
    }

    #[test]
    fn a_track_that_will_not_start_is_dropped_after_three_tries() {
        let eligible = list(&["broken"]);
        let context = Context {
            eligible: &eligible,
            delay: Some((20, 20)),
        };
        let mut manager = Manager::new(1);
        for _ in 0..MAX_FAILURES {
            run_to_play(&mut manager, &context).unwrap();
            manager.tick(Observed::Stopped, &context);
        }
        assert_eq!(manager.failed().collect::<Vec<_>>(), ["broken"]);
        assert!(run_to_play(&mut manager, &context).is_none());
        manager.forget_failures();
        assert!(run_to_play(&mut manager, &context).is_some());
    }
}
