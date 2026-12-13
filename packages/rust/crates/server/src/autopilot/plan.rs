//! What a program shows at a time. The answer is a function of the program,
//! the lengths of its Stage scenes, the seed and the time: the engine works
//! it out again at each tick, and replays no history.

use super::model::{DAY_S, Program, Random, Scene};

/// One stretch of the timeline. Times are in seconds from the start of the
/// program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Slot {
    /// `None` is the base scene.
    pub(crate) scene: Option<Scene>,
    pub(crate) from: i64,
    pub(crate) until: i64,
}

/// `SplitMix64`: a small generator that gives the same draws for one seed on
/// every platform.
struct Draws(u64);

impl Draws {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// From `low` to `high`, both included.
    fn between(&mut self, low: u32, high: u32) -> i64 {
        let span = u64::from(high.saturating_sub(low)) + 1;
        i64::from(low) + i64::try_from(self.next() % span).unwrap_or(0)
    }
}

/// The length of a play in seconds, or 0 for a scene that cannot play.
/// `length` gives the length of a Stage scene.
fn play(scene: &Scene, duration: Option<u32>, length: &impl Fn(&Scene) -> Option<u32>) -> i64 {
    let seconds = match scene {
        Scene::Basic { .. } => duration,
        Scene::Stage { .. } => length(scene),
    };
    i64::from(seconds.unwrap_or(0))
}

/// The timed scenes of one round, sorted. A timed scene that starts during
/// another one cuts it.
fn windows<'a>(
    program: &'a Program,
    length: &impl Fn(&Scene) -> Option<u32>,
) -> Vec<(i64, i64, &'a Scene)> {
    let mut list: Vec<(i64, i64, &Scene)> = program
        .timed
        .iter()
        .filter_map(|timed| {
            let start = i64::from(timed.at_s);
            let long = play(&timed.scene, timed.duration_s, length);
            (long > 0).then_some((start, start + long, &timed.scene))
        })
        .collect();
    list.sort_by_key(|window| window.0);
    let starts: Vec<i64> = list.iter().map(|window| window.0).collect();
    for (at, window) in list.iter_mut().enumerate() {
        if let Some(next) = starts.get(at + 1) {
            window.1 = window.1.min(*next);
        }
    }
    list.retain(|window| window.1 > window.0);
    list
}

#[cfg(test)]
pub(crate) fn round(program: &Program, length: &impl Fn(&Scene) -> Option<u32>) -> i64 {
    period(&windows(program, length))
}

/// The length of one round: the end of the last timed scene, or one day
/// for a program with no timed scene. The timeline starts again after it.
fn period(windows: &[(i64, i64, &Scene)]) -> i64 {
    windows
        .iter()
        .map(|window| window.1)
        .max()
        .unwrap_or(i64::from(DAY_S))
}

/// What the program shows `elapsed` seconds after its start.
pub(crate) fn at(
    program: &Program,
    length: &impl Fn(&Scene) -> Option<u32>,
    seed: u64,
    elapsed: i64,
) -> Slot {
    let windows = windows(program, length);
    let period = period(&windows);
    let elapsed = elapsed.max(0);
    let (count, t) = (elapsed / period, elapsed % period);
    let zero = count * period;
    let slot = |scene: Option<&Scene>, from: i64, until: i64| Slot {
        scene: scene.cloned(),
        from: zero + from,
        until: zero + until,
    };
    if let Some(window) = windows.iter().find(|w| w.0 <= t && t < w.1) {
        return slot(Some(window.2), window.0, window.1);
    }
    let next_timed = |from: i64| {
        windows
            .iter()
            .map(|w| w.0)
            .find(|start| *start > from)
            .unwrap_or(period)
    };
    let last_timed = windows
        .iter()
        .map(|w| w.1)
        .filter(|end| *end <= t)
        .max()
        .unwrap_or(0);
    let mut draws = Draws(seed ^ u64::try_from(count).unwrap_or(0).wrapping_mul(0xA24B_AED4));
    let mut entries: Vec<Entry<'_>> = program
        .random
        .iter()
        .map(|random| Entry {
            long: play(&random.scene, random.duration_s, length),
            random,
            ready: 0,
        })
        .filter(|entry| entry.long > 0)
        .collect();
    for entry in &mut entries {
        entry.ready = draws.between(entry.random.min_s, entry.random.max_s);
    }
    let (mut cursor, mut last) = (0, None::<usize>);
    let alone = entries.len() == 1;
    loop {
        let can = |index: usize| alone || last != Some(index);
        let open = entries.iter().enumerate().filter(|(i, _)| can(*i));
        let Some(next) = open.map(|(_, entry)| entry.ready).min() else {
            break;
        };
        let mut start = next.max(cursor);
        while let Some(window) = windows.iter().find(|w| w.0 <= start && start < w.1) {
            start = window.1;
        }
        if start >= period {
            break;
        }
        let pick = pick(&mut draws, &entries, start, &can);
        let Some(entry) = entries.get_mut(pick) else {
            break;
        };
        let end = (start + entry.long).min(next_timed(start));
        if t < start {
            return slot(None, cursor.max(last_timed), start.min(next_timed(t)));
        }
        if t < end {
            return slot(Some(&entry.random.scene), start, end);
        }
        entry.ready = end + draws.between(entry.random.min_s, entry.random.max_s);
        (cursor, last) = (end, Some(pick));
    }
    slot(None, cursor.max(last_timed), next_timed(t))
}

/// A random scene and its state in the round.
struct Entry<'a> {
    /// The length of a play, in seconds.
    long: i64,
    random: &'a Random,
    /// The first time that it can play again.
    ready: i64,
}

/// A random scene that is ready at `start`, by weight.
fn pick(
    draws: &mut Draws,
    entries: &[Entry<'_>],
    start: i64,
    can: &impl Fn(usize) -> bool,
) -> usize {
    let open: Vec<(usize, u64)> = entries
        .iter()
        .enumerate()
        .filter(|(index, entry)| can(*index) && entry.ready <= start)
        .map(|(index, entry)| (index, u64::from(entry.random.weight)))
        .collect();
    let total: u64 = open.iter().map(|(_, weight)| weight).sum();
    let mut roll = draws.next() % total.max(1);
    for (index, weight) in &open {
        if roll < *weight {
            return *index;
        }
        roll -= weight;
    }
    open.first().map_or(0, |(index, _)| *index)
}
