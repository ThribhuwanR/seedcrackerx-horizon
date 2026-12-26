// Benchmarks: cargo test --release --test bench -- --ignored --nocapture --test-threads 1
use mod_seedcrackerx_continued::scx_cracker_lift::search;
use mod_seedcrackerx_continued::scx_cracker_time_machine::TimeMachine;
use mod_seedcrackerx_continued::scx_feature::FeatureData;
use mod_seedcrackerx_continued::scx_features::Features;
use mod_seedcrackerx_continued::scx_save as save;
use mod_seedcrackerx_continued::scx_version::MCVersion;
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
    use mod_seedcrackerx_continued::scx_finder::SearchPositions;
    time("join, features", || (0..100).map(|_| Features::new(MCVersion::latest()).structures().count()).sum());
    time("join, search positions times 100", || (0..100).map(|_| SearchPositions::reload_height(-64, 320).height_context.get_height() as usize).sum());
}

/// What runs on the game's own thread: copying a chunk, and looking at the finds once a second.
#[test]
#[ignore = "a benchmark"]
fn on_the_game_thread() {
    use mod_seedcrackerx_continued::scx_cracker_data::Host;
    use mod_seedcrackerx_continued::scx_cracker_storage::DataStorage;
    use mod_seedcrackerx_continued::scx_known::Book;
    use mod_seedcrackerx_continued::scx_snapshot::Section;
    use mod_seedcrackerx_continued::scx_wait::Progress;
    use std::sync::Arc;
    // A chunk as the game gives it: 24 sections, of up to forty kinds of blocks each.
    let palette: Vec<String> = (0..40).map(|i| format!("minecraft:oak_stairs[facing=north,half=bottom,shape=straight,waterlogged=false,n={i}]")).collect();
    let blocks: Vec<u16> = (0..4096).map(|i| (i * 7 % 40) as u16).collect();
    let biome = ["minecraft:plains".to_owned()];
    time("copy a chunk times 1000", || (0..24_000).map(|_| Section::new(&palette, &blocks, &biome, &[0; 64]).may_hold(&["chest"]) as usize).sum());

    struct Quiet;
    impl Host for Quiet {
        fn tell(&self, _: &str) {}
        fn debug(&self, _: &str) {}
        fn print_seed(&self, _: &str, _: i64) {}
        fn version(&self) -> MCVersion {
            MCVersion::latest()
        }
        fn world_seed_found(&self, _: i64) {}
    }
    let storage = DataStorage::new(Arc::new(Quiet));
    let mut lines: Vec<String> = (0..120).map(|i| format!("dungeon;{};{};{}", i * 97, i % 60 - 30, i * 53)).collect();
    lines.extend((0..12).map(|i| format!("shipwreck;{};{}", i * 24 + 3, i)));
    lines.extend((0..4).map(|i| format!("monument;{};{}", i * 32 + 9, 11)));
    for d in read(&lines.iter().map(String::as_str).collect::<Vec<_>>()) {
        storage.add_base_data(d, Arc::new(|_: &DataStorage| {}));
    }
    storage.tick().unwrap().join().unwrap();
    let mut book = Book::open("", &storage);
    time("once a second times 1000", || (0..1000).map(|_| Progress::of(&storage).dungeons + usize::from(book.learn(&storage))).sum());
    let mut known = Book::open(&format!("seed;{WORLD}"), &storage);
    time("once a second with a known seed times 1000", || (0..1000).map(|_| usize::from(known.learn(&storage))).sum());
}
