// What the mod takes from the PC while playing: processor time and memory. SCX_STATES and SCX_LOAD (a dump) as for generated.rs.
// cargo test --release --test load -- --ignored --nocapture --test-threads 1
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
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant};

struct Count;
static NOW: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        MOST.fetch_max(NOW.fetch_add(l.size(), Relaxed) + l.size(), Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        NOW.fetch_sub(l.size(), Relaxed);
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static COUNT: Count = Count;
fn mb(bytes: usize) -> f64 {
    bytes as f64 / 1048576.0
}

#[test]
#[ignore = "a benchmark, needs a saved world"]
fn while_playing() {
    let states: Vec<String> = std::fs::read_to_string(std::env::var("SCX_STATES").unwrap()).unwrap().lines().map(str::to_owned).collect();
    let world = read(std::path::Path::new(&std::env::var("SCX_LOAD").unwrap()), &states);
    let kinds: std::collections::HashMap<(i32, i32), u32> = world.keys().map(|p| (*p, SIGNATURES.iter().filter(|(_, b)| world[p].may_hold(&[b])).fold(0, |k, (t, _)| k | bit(*t)))).collect();
    let before = NOW.load(Relaxed);
    let storage = DataStorage::new(Arc::new(TestHost::default()));
    let mut s = Scanner::new(Setup {
        dimension: Dimension::Overworld,
        context: Arc::new(FinderContext { features: Arc::new(Features::new(MCVersion::latest())), search: Arc::new(SearchPositions::reload_height(-64, 320)), storage: storage.clone() }),
        control: Arc::<FinderControl>::default(),
        enabled: Arc::new(AtomicUsize::new(usize::MAX)),
    });
    println!("before the first chunk: {:.1} MB", mb(NOW.load(Relaxed) - before));
    let (cx, cz) = (world.keys().map(|p| p.0).sum::<i32>() / world.len() as i32, world.keys().map(|p| p.1).sum::<i32>() / world.len() as i32);
    let mut near: Vec<(i32, i32)> = world.keys().copied().collect();
    near.sort_by_key(|p| ((p.0 - cx).pow(2) + (p.1 - cz).pow(2), *p));
    let start = Instant::now();
    let mut asks = std::collections::VecDeque::new();
    s.take(Message::At((cx, cz)), start);
    MOST.store(NOW.load(Relaxed), Relaxed);
    let (mut came, mut busy, mut copies, mut worst) = (0, Duration::ZERO, 0, Duration::ZERO);
    let mut ms = 0u64;
    // The thread wakes every 20 ms; each second 100 chunks come and up to 80 copies are handed over.
    while came < near.len() || !asks.is_empty() || ms < 60_000 {
        let now = start + Duration::from_millis(ms);
        let mut new = Vec::new();
        for p in near.iter().skip(came).take(2) {
            new.push(Message::Came(*p, kinds[p]));
        }
        came = (came + 2).min(near.len());
        for _ in 0..if ms % 50 < 20 { 4 } else { 0 } {
            if let Some(p) = asks.pop_front() {
                copies += 1;
                new.push(Message::Copy(p, Some(world[&p].clone())));
            }
        }
        let t = Instant::now();
        for m in new {
            s.take(m, now);
        }
        asks.extend(s.step(now, 32).0);
        busy += t.elapsed();
        worst = worst.max(t.elapsed());
        ms += 20;
    }
    println!("{} chunks: {:.0} ms of work over {} s, longest step {:.1} ms, {} scans, {copies} copies, at most {:.1} MB, {:.1} MB after", near.len(), busy.as_secs_f64() * 1000.0, ms / 1000, worst.as_secs_f64() * 1000.0, s.scans, mb(MOST.load(Relaxed) - before), mb(NOW.load(Relaxed) - before));
    // Standing still while things change round the player: the thread wakes for each change.
    let mut rng = 1u64;
    let mut busy = Duration::ZERO;
    let steps = 3000;
    for _ in 0..steps {
        ms += 20;
        let now = start + Duration::from_millis(ms);
        rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let p = near[(rng >> 33) as usize % near.len().min(300)];
        let t = Instant::now();
        s.take(Message::Came(p, kinds[&p]), now);
        asks.extend(s.step(now, 32).0);
        busy += t.elapsed();
    }
    println!("standing still, 50 changes a second: {:.2} ms of work a second", busy.as_secs_f64() * 1000.0 / (steps as f64 / 50.0));
}
