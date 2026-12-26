// Benchmarks: cargo test --release --test bench -- --ignored --nocapture --test-threads 1
use mod_seedcrackerx::scx_cracker_lift::search;
use mod_seedcrackerx::scx_cracker_time_machine::TimeMachine;
use mod_seedcrackerx::scx_feature::FeatureData;
use mod_seedcrackerx::scx_features::Features;
use mod_seedcrackerx::scx_save as save;
use mod_seedcrackerx::scx_version::MCVersion;
use std::time::Instant;

const WORLD: i64 = -2305637801514374855;

fn read(lines: &[&str]) -> Vec<FeatureData> {
    let f = Features::new(MCVersion::latest());
    lines.iter().map(|l| save::read(l, &f).unwrap()).collect()
}

fn time(name: &str, mut f: impl FnMut() -> usize) {
    let mut t = Vec::new();
    let mut n = 0;
    for _ in 0..3 {
        let s = Instant::now();
        n = f();
        t.push(s.elapsed().as_secs_f64());
    }
    t.sort_by(f64::total_cmp);
    println!("{name}: median {:.3} s (min {:.3}, max {:.3}), result {n}", t[1], t[0], t[2]);
}

#[test]
#[ignore = "a benchmark"]
fn structures() {
    let five = ["shipwreck;-8;90", "shipwreck;10;61", "trial_chambers;10;71", "trial_chambers;15;19", "monument;-18;102"];
    let places = TimeMachine::places(&read(&five));
    time("structure search, five structures", || search(&places, 2, &|| false).len());
}

#[test]
#[ignore = "a benchmark"]
fn dungeons() {
    let d = read(&["dungeon;-106;-8;-44", "dungeon;-117;-23;84", "dungeon;-11;-25;1574", "dungeon;-73;11;903", "dungeon;138;37;33", "dungeon;228;43;13"]);
    // The right one is the last of two thousand.
    let mut seeds: Vec<i64> = (0..1999i64).map(|n| n.wrapping_mul(0x5851F42D4C957F2D) >> 16 & ((1 << 48) - 1)).collect();
    seeds.push(WORLD & ((1 << 48) - 1));
    let tm = TimeMachine::new();
    tm.set_threads(2);
    time("world seed search, 2000 structure seeds", || {
        let f = tm.fitting(&seeds, &d, 0);
        assert_eq!(f, [WORLD]);
        f.len()
    });
}

#[test]
#[ignore = "a benchmark"]
fn joining() {
    use mod_seedcrackerx::scx_finder::SearchPositions;
    time("join, features", || (0..100).map(|_| Features::new(MCVersion::latest()).structures().count()).sum());
    time("join, search positions times 100", || (0..100).map(|_| SearchPositions::reload_height(-64, 320).height_context.get_height() as usize).sum());
}
