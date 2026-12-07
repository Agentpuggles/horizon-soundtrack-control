//! Weighted picks that avoid repeating recent tracks.

use std::collections::VecDeque;

/// The most recent tracks a pick avoids.
const MEMORY: usize = 12;

/// A small xorshift generator; the picks need variety, not secrecy.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// A number in `min..=max`.
    pub fn range(&mut self, min: u32, max: u32) -> u32 {
        if min >= max {
            return min;
        }
        let span = u64::from(max - min) + 1;
        min + (self.next_u64() % span) as u32
    }
}

#[derive(Clone, Debug, Default)]
pub struct History(VecDeque<String>);

impl History {
    pub fn remember(&mut self, id: &str) {
        self.0.retain(|old| old != id);
        self.0.push_back(id.to_owned());
        while self.0.len() > MEMORY {
            self.0.pop_front();
        }
    }

    /// The last `count` tracks played.
    fn recent(&self, count: usize) -> impl Iterator<Item = &String> {
        self.0.iter().rev().take(count)
    }
}

/// Picks one of `candidates` (id, weight) by weight. Up to half of them that
/// played most recently sit out; a lone candidate may repeat. `None` only when
/// nothing has a weight.
pub fn pick<'a>(
    candidates: &'a [(String, u8)],
    history: &History,
    rng: &mut Rng,
) -> Option<&'a str> {
    let usable = candidates.iter().filter(|(_, w)| *w > 0).count();
    let sit_out = if usable > 1 {
        (usable / 2).clamp(1, MEMORY)
    } else {
        0
    };
    let fresh: Vec<&(String, u8)> = candidates
        .iter()
        .filter(|(id, w)| *w > 0 && !history.recent(sit_out).any(|r| r == id))
        .collect();
    let total: u64 = fresh.iter().map(|(_, w)| u64::from(*w)).sum();
    if total == 0 {
        return candidates
            .iter()
            .find(|(_, w)| *w > 0)
            .map(|(id, _)| id.as_str());
    }
    let mut at = rng.next_u64() % total;
    for (id, weight) in fresh {
        let weight = u64::from(*weight);
        if at < weight {
            return Some(id);
        }
        at -= weight;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(items: &[(&str, u8)]) -> Vec<(String, u8)> {
        items.iter().map(|(i, w)| ((*i).to_owned(), *w)).collect()
    }

    #[test]
    fn nothing_to_pick() {
        let mut rng = Rng::new(1);
        assert_eq!(pick(&[], &History::default(), &mut rng), None);
        assert_eq!(
            pick(&list(&[("a", 0)]), &History::default(), &mut rng),
            None
        );
    }

    #[test]
    fn weights_steer_the_picks() {
        let candidates = list(&[("rare", 1), ("often", 9), ("never", 0)]);
        let mut rng = Rng::new(7);
        let mut often = 0;
        for _ in 0..1000 {
            match pick(&candidates, &History::default(), &mut rng) {
                Some("often") => often += 1,
                Some("rare") => {}
                other => panic!("{other:?}"),
            }
        }
        assert!((850..950).contains(&often), "{often}");
    }

    #[test]
    fn the_same_track_does_not_play_twice_in_a_row() {
        let candidates = list(&[("a", 10), ("b", 1), ("c", 1)]);
        let mut history = History::default();
        let mut rng = Rng::new(3);
        let mut last = String::new();
        for _ in 0..200 {
            let next = pick(&candidates, &history, &mut rng).unwrap().to_owned();
            assert_ne!(next, last);
            history.remember(&next);
            last = next;
        }
    }

    #[test]
    fn a_lone_track_may_repeat() {
        let candidates = list(&[("only", 5)]);
        let mut history = History::default();
        history.remember("only");
        assert_eq!(pick(&candidates, &history, &mut Rng::new(1)), Some("only"));
    }
}
