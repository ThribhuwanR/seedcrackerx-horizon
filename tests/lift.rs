// The search from structures: that it agrees with the library's own test, finds the seed from few and mixed structures, and
// takes no longer than it says.
use mod_seedcrackerx_continued::scx_cracker_lift::{search, Outlook, Place};
use mod_seedcrackerx_continued::scx_cracker_time_machine::TimeMachine;
use mod_seedcrackerx_continued::scx_feature::{Feature, FeatureData};
use mod_seedcrackerx_continued::scx_features::Features;
use mod_seedcrackerx_continued::scx_rand::ChunkRand;
use mod_seedcrackerx_continued::scx_version::MCVersion;
use std::time::Instant;

fn finds(lines: &[(&str, i32, i32)]) -> Vec<FeatureData> {
    let features = Features::new(MCVersion::latest());
    lines.iter().map(|(name, x, z)| FeatureData::structure(features.structures().find(|f| f.name() == *name).unwrap(), *x, *z)).collect()
}

/// Real finds, from a world made and played in the game.
const WORLD: i64 = -2305637801514374855;
const FOUND: [(&str, i32, i32); 8] = [("shipwreck", -8, 90), ("shipwreck", 10, 61), ("trial_chambers", 10, 71), ("trial_chambers", 15, 19), ("monument", -18, 102), ("shipwreck", 10, 91), ("shipwreck", 15, 113), ("trial_chambers", 9, 108)];

#[test]
fn a_place_fits_the_seeds_the_library_says() {
    let features = Features::new(MCVersion::latest());
    let (mut rand, mut fit) = (ChunkRand::new(), 0);
    for f in features.structures() {
        let Feature::Structure(s) = &**f else { continue };
        if s.name().contains("outpost") {
            continue;
        }
        for n in 0..40_000i64 {
            let seed = n.wrapping_mul(0x5851F42D4C957F2D) >> 16 & ((1 << 48) - 1);
            // Half of them where that seed puts one, so both answers come up.
            let (rx, rz) = ((n % 41) as i32 - 20, (n % 37) as i32 - 18);
            let at = if n % 2 == 0 { s.get_in_region(seed, rx, rz, &mut rand) } else { None };
            let (x, z) = at.map_or((rx * 7, rz * 5), |p| (p.x, p.z));
            let d = FeatureData::structure(f, x, z);
            let library = d.test_start(seed, &mut rand);
            fit += usize::from(library);
            assert_eq!(Place::of(&d).unwrap().fits(seed as u64), library, "{} {x} {z} {seed}", s.name());
        }
    }
    assert!(fit > 100_000, "{fit}");
}

#[test]
fn eight_real_finds_leave_the_one_seed() {
    let places = TimeMachine::places(&finds(&FOUND));
    assert_eq!(search(&places, 2, &|| false), [WORLD as u64 & ((1 << 48) - 1)]);
}

#[test]
#[ignore = "slow without --release"]
fn few_finds_are_enough_and_in_time() {
    for n in 3..=8 {
        let places = TimeMachine::places(&finds(&FOUND[..n]));
        let o = Outlook::of(&places);
        let t = Instant::now();
        if !o.is_ready() {
            println!("{n}: {:.0} seeds expected, {:.1e} to go through: waits", o.seeds, o.work);
            continue;
        }
        let seeds = search(&places, 2, &|| false);
        println!("{n}: {:.1} seeds expected, {:.1e} to go through: {} in {:.1?}", o.seeds, o.work, seeds.len(), t.elapsed());
        assert!(seeds.contains(&(WORLD as u64 & ((1 << 48) - 1))));
    }
    // Close to the most work it takes on.
    let slow = [FOUND[2], FOUND[3], FOUND[7], ("trial_chambers", 12, 48)];
    let places = TimeMachine::places(&finds(&slow));
    let (o, t) = (Outlook::of(&places), Instant::now());
    let n = search(&places, 2, &|| false).len();
    println!("trial chambers only: {:.0} expected, {:.1e} to go through (ready: {}): {n} in {:.1?}", o.seeds, o.work, o.is_ready(), t.elapsed());
}

/// Dungeons of the same world, as the mod saved them.
const DUNGEONS: [(i32, i32, i32); 12] = [(-106, -8, -44), (-117, -23, 84), (-11, -25, 1574), (-73, 11, 903), (138, 37, 33), (228, 43, 13), (305, 1, 1021), (331, 30, 1168), (4, 20, 219), (239, -54, 748), (344, -18, 1098), (20, -6, 209)];

struct Quiet(std::sync::Mutex<Option<i64>>);
impl mod_seedcrackerx_continued::scx_cracker_data::Host for Quiet {
    fn tell(&self, m: &str) {
        println!("  {m}");
    }
    fn debug(&self, _: &str) {}
    fn print_seed(&self, m: &str, seed: i64) {
        println!("  {m} {seed}");
    }
    fn version(&self) -> MCVersion {
        MCVersion::latest()
    }
    fn world_seed_found(&self, seed: i64) {
        *self.0.lock().unwrap() = Some(seed);
    }
}

#[test]
#[ignore = "slow without --release"]
fn four_or_five_structures_and_dungeons_give_the_seed() {
    use mod_seedcrackerx_continued::scx_cracker_storage::DataStorage;
    use std::sync::Arc;
    let features = Features::new(MCVersion::latest());
    for n in [4, 5] {
        let host = Arc::new(Quiet(Default::default()));
        let storage = DataStorage::new(host.clone());
        let dungeons = DUNGEONS.iter().map(|(x, y, z)| mod_seedcrackerx_continued::scx_save::read(&format!("dungeon;{x};{y};{z}"), &features).unwrap());
        let structures = FOUND[..n].iter().map(|(name, x, z)| mod_seedcrackerx_continued::scx_save::read(&format!("{name};{x};{z}"), &features).unwrap());
        for d in dungeons.chain(structures) {
            storage.add_base_data(d, Arc::new(|s: &DataStorage| s.get_time_machine().poke(s, None)));
        }
        if let Ok(n) = std::env::var("SCX_THREADS") {
            storage.get_time_machine().set_threads(n.parse().unwrap());
        }
        let t = Instant::now();
        storage.tick().unwrap().join().unwrap();
        println!("{n} structures: {:.1?}", t.elapsed());
        assert_eq!(*host.0.lock().unwrap(), Some(WORLD));
    }
}

/// The quick test of the search and the plain one say the same, for right seeds, wrong ones, and with some left out.
#[test]
fn the_quick_dungeon_test_agrees_with_the_plain_one() {
    use mod_seedcrackerx_continued::scx_cracker_dungeons::{Dungeons, LANES};
    use mod_seedcrackerx_continued::scx_worldgen_random::WorldgenRandom;
    let features = Features::new(MCVersion::latest());
    let data: Vec<FeatureData> = DUNGEONS.iter().map(|(x, y, z)| mod_seedcrackerx_continued::scx_save::read(&format!("dungeon;{x};{y};{z}"), &features).unwrap()).collect();
    let mut rand = WorldgenRandom::new(0);
    let (mut yes, mut no, mut maybe) = (0, 0, 0);
    // Where random worlds put their dungeons, asked of that world and of another.
    for n in 1..60_000i64 {
        let world = n.wrapping_mul(0x5851F42D4C957F2D);
        let (cx, cz) = ((n % 977) as i32 - 488, (n % 1013) as i32 - 506);
        let deep = n % 2 == 0;
        let seed = rand.set_decoration_seed(world, cx << 4, cz << 4);
        rand.set_feature_seed(seed, if deep { 3 } else { 2 }, 3);
        for _ in 0..n % 4 {
            for bound in [16, 16, if deep { 58 } else { 320 }, 2, 2] {
                rand.next_int_bound(bound);
            }
        }
        let (x, z) = (rand.next_int_bound(16), rand.next_int_bound(16));
        let y = if deep { rand.next_int_bound(58) - 58 } else { rand.next_int_bound(320) };
        let (x, z) = ((cx << 4) + x, (cz << 4) + z);
        let d = if deep { FeatureData::deep_dungeon(features.deep_dungeon.as_ref().unwrap(), x, y, z, None) } else { FeatureData::dungeon(features.dungeon.as_ref().unwrap(), x, y, z, None, None, None, None) };
        for w in [world, world ^ 1] {
            let plain = d.test_start_world(w, &mut rand);
            if plain { yes += 1 } else { no += 1 }
            let quick = Dungeons::new(std::slice::from_ref(&d));
            assert_eq!(quick.fit(w, 0), plain, "{w} {cx} {cz} {deep}");
            // Side by side, in any place among the others, it is never passed over.
            let at = n as usize % LANES;
            let lanes: [i64; LANES] = std::array::from_fn(|i| w ^ (i as i64 ^ at as i64) << 40);
            let might = quick.might_fit(&lanes);
            assert!(!plain || might >> at & 1 == 1, "{w} {cx} {cz} {deep}");
            maybe += might.count_ones();
        }
    }
    assert!(yes > 50_000 && no > 50_000, "{yes} {no}");
    assert!(maybe < 100_000, "{maybe} of a million: too many are left to the exact test");
    let all = Dungeons::new(&data);
    assert!(all.fit(WORLD, 0) && !all.fit(WORLD + 1, 0) && all.fit(WORLD + 1, data.len()));
}

/// The real finds, some of them, with one that the seed does not put there; dungeons arrive after it. What came out, and what was said.
fn with_a_fake(real: usize, fake: (&str, i32, i32), dungeons: usize) -> (Option<i64>, Vec<String>, std::time::Duration) {
    use mod_seedcrackerx_continued::scx_cracker_storage::DataStorage;
    use std::sync::{Arc, Mutex};
    struct Said(Mutex<Vec<String>>, Mutex<Option<i64>>);
    impl mod_seedcrackerx_continued::scx_cracker_data::Host for Said {
        fn tell(&self, m: &str) {
            self.0.lock().unwrap().push(m.to_owned());
        }
        fn debug(&self, _: &str) {}
        fn print_seed(&self, _: &str, _: i64) {}
        fn version(&self) -> MCVersion {
            MCVersion::latest()
        }
        fn world_seed_found(&self, seed: i64) {
            *self.1.lock().unwrap() = Some(seed);
        }
    }
    let features = Features::new(MCVersion::latest());
    let host = Arc::new(Said(Mutex::default(), Mutex::default()));
    let storage = DataStorage::new(host.clone());
    let read = |l: String| mod_seedcrackerx_continued::scx_save::read(&l, &features).unwrap();
    let t = Instant::now();
    let mut lines = vec![format!("{};{};{}", fake.0, fake.1, fake.2)];
    lines.extend(FOUND[..real].iter().map(|(n, x, z)| format!("{n};{x};{z}")));
    lines.extend(DUNGEONS[..dungeons].iter().map(|(x, y, z)| format!("dungeon;{x};{y};{z}")));
    // One at a time, as they come in the game.
    for l in lines {
        storage.add_base_data(read(l), Arc::new(|s: &DataStorage| s.get_time_machine().poke(s, None)));
        while let Some(t) = storage.tick() {
            t.join().unwrap();
        }
    }
    let out = (*host.1.lock().unwrap(), host.0.lock().unwrap().clone(), t.elapsed());
    out
}

#[test]
#[ignore = "slow without --release"]
fn a_fake_structure_is_left_out_once_the_dungeons_say_so() {
    // A chest on a beach, a witch hut and a temple, each where the seed has none.
    for fake in [("buried_treasure", 40, 41), ("swamp_hut", 70, 5), ("desert_pyramid", -40, 12)] {
        for real in 4..=8 {
            let (seed, said, took) = with_a_fake(real, fake, 12);
            println!("{} and {real} real ones: {seed:?} in {took:.1?}\n    {}", fake.0, said.join("\n    "));
            if real >= 5 {
                assert_eq!(seed, Some(WORLD), "{fake:?} {real}");
            } else {
                assert!(seed.is_none_or(|s| s == WORLD));
            }
        }
    }
}
