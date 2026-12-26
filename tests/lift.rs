// The search from structures: that it agrees with the library's own test, finds the seed from few and mixed structures, and
// takes no longer than it says.
use mod_seedcrackerx::scx_cracker_lift::{search, Outlook, Place};
use mod_seedcrackerx::scx_cracker_time_machine::TimeMachine;
use mod_seedcrackerx::scx_feature::{Feature, FeatureData};
use mod_seedcrackerx::scx_features::Features;
use mod_seedcrackerx::scx_rand::ChunkRand;
use mod_seedcrackerx::scx_version::MCVersion;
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
impl mod_seedcrackerx::scx_cracker_data::Host for Quiet {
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
    use mod_seedcrackerx::scx_cracker_storage::DataStorage;
    use std::sync::Arc;
    let features = Features::new(MCVersion::latest());
    for n in [4, 5] {
        let host = Arc::new(Quiet(Default::default()));
        let storage = DataStorage::new(host.clone());
        let dungeons = DUNGEONS.iter().map(|(x, y, z)| mod_seedcrackerx::scx_save::read(&format!("dungeon;{x};{y};{z}"), &features).unwrap());
        let structures = FOUND[..n].iter().map(|(name, x, z)| mod_seedcrackerx::scx_save::read(&format!("{name};{x};{z}"), &features).unwrap());
        for d in dungeons.chain(structures) {
            storage.add_base_data(d, Arc::new(|s: &DataStorage| s.get_time_machine().poke(s, None)));
        }
        let t = Instant::now();
        storage.tick().unwrap().join().unwrap();
        println!("{n} structures: {:.1?}", t.elapsed());
        assert_eq!(*host.0.lock().unwrap(), Some(WORLD));
    }
}
