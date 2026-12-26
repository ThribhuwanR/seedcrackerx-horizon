// SCX_TIMING names the dump of a world with a shipwreck at chunk 25, 3 (New World (2), where 0.3.1 took up to 50 s).
// Chunks arriving and changing over time, with the few copies a tick the game's thread has time for.
#[allow(dead_code)]
#[path = "generated.rs"]
mod g;
use g::*;
use mod_seedcrackerx_continued::scx_cracker_storage::DataStorage;
use mod_seedcrackerx_continued::scx_dimension::Dimension;
use mod_seedcrackerx_continued::scx_features::Features;
use mod_seedcrackerx_continued::scx_finder::{FinderContext, FinderControl, SearchPositions};
use mod_seedcrackerx_continued::scx_scanner::{bit, Message, Scanner, Setup, SIGNATURES};
use mod_seedcrackerx_continued::scx_version::MCVersion;
use std::sync::{atomic::AtomicUsize, Arc};
use std::time::{Duration, Instant};

#[test]
#[ignore = "needs a saved world"]
fn how_long_it_takes() {
    let states: Vec<String> = std::fs::read_to_string(std::env::var("SCX_STATES").unwrap()).unwrap().lines().map(str::to_owned).collect();
    let world = read(std::path::Path::new(&std::env::var("SCX_TIMING").unwrap()), &states);
    let kinds = |p: &(i32, i32)| SIGNATURES.iter().filter(|(_, b)| world[p].may_hold(&[b])).fold(0, |k, (t, _)| k | bit(*t));
    for (copies, touch) in [(1, 0.0), (1, 0.02), (1, 0.2), (1, 1.0), (4, 0.02), (4, 1.0)] {
        let host = Arc::new(TestHost::default());
        let storage = DataStorage::new(host);
        let mut s = Scanner::new(Setup {
            dimension: Dimension::Overworld,
            context: Arc::new(FinderContext { features: Arc::new(Features::new(MCVersion::latest())), search: Arc::new(SearchPositions::reload_height(-64, 320)), storage: storage.clone() }),
            control: Arc::<FinderControl>::default(),
            enabled: Arc::new(AtomicUsize::new(usize::MAX)),
        });
        let start = Instant::now();
        let at = (25, 3);
        let mut near: Vec<(i32, i32)> = world.keys().copied().filter(|p| (p.0 - at.0).abs() <= 16 && (p.1 - at.1).abs() <= 16).collect();
        near.sort_by_key(|p| (p.0 - at.0).pow(2) + (p.1 - at.1).pow(2));
        let mut asks: Vec<(i32, i32)> = Vec::new();
        let (mut came, mut rng, mut total, mut done) = (0, 1u64, 0, None);
        s.take(Message::At(at), start);
        for tick in 0..6000u64 {
            let now = start + Duration::from_millis(50 * tick);
            // Forty chunks a second arrive, nearest first; loaded ones are touched with the given chance a second.
            for p in near.iter().skip(came).take(2) { s.take(Message::Came(*p, kinds(p)), now); }
            came = (came + 2).min(near.len());
            for p in &near[..came] {
                rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                if ((rng >> 33) as f64 / (1u64 << 31) as f64) < touch / 20.0 { s.take(Message::Came(*p, kinds(p)), now); }
            }
            for _ in 0..copies { if !asks.is_empty() { let p = asks.remove(0); total += 1; s.take(Message::Copy(p, Some(world[&p].clone())), now); } }
            asks.extend(s.step(now, 32).0);
            if let Some(t) = storage.tick() { t.join().unwrap(); }
            if done.is_none() && storage.base_data().iter().any(|d| d.feature.name() == "shipwreck") { done = Some(tick as f64 / 20.0); break; }
        }
        assert!(done.is_some_and(|d| d < 5.0));
        println!("{copies} copies a tick, each chunk changed {touch} times a second: wreck found after {done:?} s, {total} copies");
    }
}
