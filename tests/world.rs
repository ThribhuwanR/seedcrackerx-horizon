// The whole mod but the game: a world is made from a known seed (each structure's own blocks where the seed puts it, dungeons
// where the full seed puts them), cut into chunks the way the game hands them over, and given to the scanner. The seed that
// comes out must be the one that went in. The seed itself is never given to the mod.
use mod_seedcrackerx_continued::scx_cracker_data::Host;
use mod_seedcrackerx_continued::scx_cracker_storage::DataStorage;
use mod_seedcrackerx_continued::scx_dimension::Dimension;
use mod_seedcrackerx_continued::scx_feature::{Feature, StructureClass, Structure};
use mod_seedcrackerx_continued::scx_features::Features;
use mod_seedcrackerx_continued::scx_finder::{FinderContext, FinderControl, SearchPositions, TRIAL_CHAMBERS_SIZE};
use mod_seedcrackerx_continued::scx_finder_piece::{PieceFinder, PieceKind};
use mod_seedcrackerx_continued::scx_finder_structures as dsl;
use mod_seedcrackerx_continued::scx_known::{self as known, Book, Verdict};
use mod_seedcrackerx_continued::scx_level::{BlockPos, Direction};
use mod_seedcrackerx_continued::scx_rand::ChunkRand;
use mod_seedcrackerx_continued::scx_save as save;
use mod_seedcrackerx_continued::scx_scanner::{bit, Kinds, Message, Scanner, Setup, SIGNATURES};
use mod_seedcrackerx_continued::scx_snapshot::{Chunk, Section};
use mod_seedcrackerx_continued::scx_version::MCVersion;
use mod_seedcrackerx_continued::scx_wait::Progress;
use mod_seedcrackerx_continued::scx_worldgen_random::WorldgenRandom;
use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::AtomicUsize;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Default)]
struct TestHost {
    lines: Mutex<Vec<String>>,
    found: Mutex<Option<i64>>,
}

impl Host for TestHost {
    fn tell(&self, message: &str) {
        self.lines.lock().unwrap().push(message.to_owned());
    }
    fn debug(&self, _: &str) {}
    fn print_seed(&self, message: &str, seed: i64) {
        self.tell(&message.replace("${SEED}", &seed.to_string()));
    }
    fn version(&self) -> MCVersion {
        MCVersion::latest()
    }
    fn world_seed_found(&self, seed: i64) {
        *self.found.lock().unwrap() = Some(seed);
    }
}

type Blocks = HashMap<(i32, i32), HashMap<(i32, i32, i32), String>>;

#[derive(Default)]
struct World {
    blocks: Blocks,
    biomes: HashMap<(i32, i32), &'static str>,
}

impl World {
    fn set(&mut self, x: i32, y: i32, z: i32, block: &str) {
        self.blocks.entry((x >> 4, z >> 4)).or_default().insert((x & 15, y, z & 15), format!("minecraft:{block}"));
    }

    fn biome(&mut self, cx: i32, cz: i32, biome: &'static str) {
        for x in cx - 2..=cx + 2 {
            for z in cz - 2..=cz + 2 {
                self.biomes.insert((x, z), biome);
            }
        }
    }

    fn piece(&mut self, piece: &PieceFinder, at: BlockPos) {
        for (key, block) in piece.blocks() {
            let p = at.offset_pos(*key);
            self.set(p.x, p.y, p.z, block);
        }
    }

    /// The chunk as the mod API gives it: palettes of text.
    fn chunk(&self, pos: (i32, i32)) -> Chunk {
        let empty = HashMap::new();
        let blocks = self.blocks.get(&pos).unwrap_or(&empty);
        let biome = vec![format!("minecraft:{}", self.biomes.get(&pos).unwrap_or(&"forest"))];
        let sections = (-4..20)
            .map(|sy: i32| {
                let ground = if sy < 0 { "minecraft:deepslate[axis=y]" } else if sy < 4 { "minecraft:stone" } else { "minecraft:air" };
                let mut palette = vec![ground.to_owned()];
                let mut states = vec![0u16; 4096];
                for ((x, y, z), b) in blocks.iter().filter(|((_, y, _), _)| y >> 4 == sy) {
                    let slot = palette.iter().position(|p| p == b).unwrap_or_else(|| {
                        palette.push(b.clone());
                        palette.len() - 1
                    });
                    states[((y & 15) << 8 | z << 4 | x) as usize] = slot as u16;
                }
                Section::new(&palette, &states, &biome, &[0; 64])
            })
            .collect();
        Chunk { min_section: -4, sections }
    }

    /// The game side's cheap test.
    fn kinds(&self, pos: (i32, i32)) -> Kinds {
        let Some(blocks) = self.blocks.get(&pos) else { return 0 };
        SIGNATURES.iter().filter(|(_, name)| blocks.values().any(|b| b.trim_start_matches("minecraft:").split('[').next() == Some(*name))).fold(0, |k, (t, _)| k | bit(*t))
    }
}

fn turned(kind: PieceKind, d: Direction, size: [i32; 3], build: fn(&mut PieceFinder)) -> PieceFinder {
    let mut p = PieceFinder::new(kind, Some(d), size);
    build(&mut p);
    p
}

fn chunks_of(class: StructureClass, seed: i64, regions: &[(i32, i32)]) -> Vec<(i32, i32)> {
    let feature = Structure::new(class, MCVersion::latest()).unwrap();
    let mut rand = ChunkRand::new();
    regions.iter().filter_map(|(x, z)| feature.get_in_region(seed, *x, *z, &mut rand)).map(|c| (c.x, c.z)).collect()
}

/// Where the world's full seed puts a chunk's first dungeon: the decoration seed of the chunk, then the place of
/// `monster_room` in step 3 (index 2, or 3 for the deep one), then x, z and y.
fn dungeon(world_seed: i64, cx: i32, cz: i32, deep: bool) -> BlockPos {
    let mut r = WorldgenRandom::new(0);
    let decoration = r.set_decoration_seed(world_seed, cx << 4, cz << 4);
    r.set_feature_seed(decoration, if deep { 3 } else { 2 }, 3);
    let (x, z) = (r.next_int_bound(16), r.next_int_bound(16));
    let y = if deep { r.next_int_bound(58) - 58 } else { r.next_int_bound(320) };
    BlockPos::new((cx << 4) + x, y, (cz << 4) + z)
}

struct Plan {
    huts: usize,
    temples: usize,
    treasures: usize,
    trials: usize,
    dungeons: usize,
}

/// A world of the seed, with this much of it explored.
fn build(seed: i64, plan: &Plan) -> World {
    let mut w = World::default();
    let regions = [(0, 0), (-1, 0), (0, -1), (-1, -1), (1, 0), (0, 1), (1, 1), (-1, 1), (1, -1), (2, 0)];
    let facing = Direction::HORIZONTAL;
    for (i, (cx, cz)) in chunks_of(StructureClass::DesertPyramid, seed, &regions[..plan.temples]).into_iter().enumerate() {
        w.biome(cx, cz, "desert");
        w.piece(&turned(PieceKind::Piece, facing[i % 4], [21, 15, 21], dsl::desert_pyramid), BlockPos::new(cx << 4, 64, cz << 4));
    }
    for (i, (cx, cz)) in chunks_of(StructureClass::SwampHut, seed, &regions[..plan.huts]).into_iter().enumerate() {
        w.biome(cx, cz, "swamp");
        w.piece(&turned(PieceKind::Piece, facing[(i + 1) % 4], [7, 7, 9], dsl::swamp_hut), BlockPos::new(cx << 4, 66, cz << 4));
    }
    for (i, (cx, cz)) in chunks_of(StructureClass::TrialChambers, seed, &regions[..plan.trials]).into_iter().enumerate() {
        let d = facing[(i + 2) % 4];
        let at = SearchPositions::reload_height(-64, 320).trial_chambers[&d][30];
        w.piece(&turned(PieceKind::Jigsaw, d, TRIAL_CHAMBERS_SIZE, dsl::trial_chambers_end1), BlockPos::new((cx << 4) + at.x, at.y, (cz << 4) + at.z));
    }
    let treasure = Structure::new(StructureClass::BuriedTreasure, MCVersion::latest()).unwrap();
    let mut rand = ChunkRand::new();
    let treasures: Vec<(i32, i32)> = (-60..60).flat_map(|x| (-60..60).map(move |z| (x, z))).filter(|(x, z)| treasure.get_in_region(seed, *x, *z, &mut rand).is_some()).filter(|p| !w.biomes.contains_key(p) && !w.blocks.contains_key(p)).take(plan.treasures).collect();
    for (cx, cz) in treasures {
        w.biomes.insert((cx, cz), "beach");
        w.set((cx << 4) + 9, 58, (cz << 4) + 9, "chest[facing=north,type=single,waterlogged=false]");
        w.set((cx << 4) + 9, 57, (cz << 4) + 9, "sandstone");
    }
    let mut placed = 0;
    for n in 0.. {
        if placed == plan.dungeons {
            break;
        }
        let (cx, cz) = (100 + n * 3, -40);
        let p = dungeon(seed, cx, cz, n % 2 == 1);
        // A dungeon in the air is not a dungeon; only what the game would keep.
        if p.y > 60 || p.y < -56 {
            continue;
        }
        placed += 1;
        for x in -3..=3 {
            for z in -3..=3 {
                w.set(p.x + x, p.y - 1, p.z + z, if (x + z) % 2 == 0 { "mossy_cobblestone" } else { "cobblestone" });
            }
        }
        w.set(p.x, p.y, p.z, "spawner");
    }
    w
}

struct Run {
    host: Arc<TestHost>,
    storage: Arc<DataStorage>,
    copies: usize,
    chunks: usize,
    most_held: usize,
}

fn play(world: &World) -> Run {
    let host = Arc::new(TestHost::default());
    let storage = DataStorage::new(host.clone());
    let control: Arc<FinderControl> = Arc::default();
    let mut scanner = Scanner::new(Setup {
        dimension: Dimension::Overworld,
        context: Arc::new(FinderContext { features: Arc::new(Features::new(MCVersion::latest())), search: Arc::new(SearchPositions::reload_height(-64, 320)), storage: storage.clone() }),
        control,
        enabled: Arc::new(AtomicUsize::new(usize::MAX)),
    });
    let mut chunks = BTreeSet::new();
    for (x, z) in world.blocks.keys() {
        for dx in -3..=3 {
            for dz in -3..=3 {
                chunks.insert((x + dx, z + dz));
            }
        }
    }
    let mut now = Instant::now();
    for pos in &chunks {
        scanner.take(Message::Came(*pos, world.kinds(*pos)), now);
    }
    let (mut copies, mut most_held) = (0, 0);
    loop {
        let (asks, more) = scanner.step(now, 32);
        most_held = most_held.max(scanner.held().1);
        for pos in &asks {
            copies += 1;
            scanner.take(Message::Copy(*pos, Some(world.chunk(*pos))), now);
        }
        if !more {
            break;
        }
        now += Duration::from_millis(100);
    }
    if let Some(t) = storage.tick() {
        t.join().unwrap();
    }
    Run { host, storage, copies, chunks: chunks.len(), most_held }
}

/// A seed drawn at random, the one a text gives ("bhuwan" as a Java string's hash), and a long typed number.
const SEEDS: [i64; 3] = [-4_172_144_997_902_289_642, -1_381_006_157, 8_675_309_123_456_789];

#[test]
fn the_seed_of_a_world_comes_out_of_its_structures_and_dungeons() {
    for seed in SEEDS {
        let started = Instant::now();
        let r = play(&build(seed, &Plan { huts: 4, temples: 4, treasures: 2, trials: 1, dungeons: 3 }));
        let lines = r.host.lines.lock().unwrap().join("\n  ");
        println!("seed {seed}: {} of {} chunks copied, at most {} KB held, {:.1?}\n  {lines}", r.copies, r.chunks, r.most_held / 1024, started.elapsed());
        let names: Vec<_> = r.storage.base_data().iter().map(|d| d.feature.name()).collect();
        assert_eq!(names.len(), 14, "{names:?}");
        assert_eq!(*r.host.found.lock().unwrap(), Some(seed), "{lines}");
        assert_eq!(Progress::of(&r.storage).confirmed, Some(seed));
    }
}

#[test]
fn many_structure_seeds_left_are_settled_by_dungeons() {
    // Structures of two kinds only leave many structure seeds; more dungeons make up for it.
    let seed = SEEDS[0];
    let started = Instant::now();
    let r = play(&build(seed, &Plan { huts: 5, temples: 5, treasures: 0, trials: 0, dungeons: 5 }));
    println!("{:.1?}\n{}", started.elapsed(), r.host.lines.lock().unwrap().join("\n"));
    assert_eq!(*r.host.found.lock().unwrap(), Some(seed));
}

#[test]
fn without_dungeons_nothing_is_called_found() {
    for seed in SEEDS {
        let r = play(&build(seed, &Plan { huts: 4, temples: 4, treasures: 3, trials: 2, dungeons: 0 }));
        let p = Progress::of(&r.storage);
        println!("{} left, {}\n{}", p.structure_seeds, p.next(), r.host.lines.lock().unwrap().join("\n"));
        assert!(r.storage.get_time_machine().structure_seeds().contains(&(seed & 0xFFFF_FFFF_FFFF)));
        assert_eq!(p.confirmed, None);
        assert!(p.dungeons_needed() >= 2);
    }
}

#[test]
fn one_moved_spawner_does_not_hide_the_seed() {
    let seed = SEEDS[2];
    let mut w = build(seed, &Plan { huts: 4, temples: 4, treasures: 2, trials: 1, dungeons: 5 });
    // Somebody built a cobblestone floor with a spawner on it.
    for x in 0..5 {
        for z in 0..5 {
            w.set(3000 + x, 69, 3000 + z, "cobblestone");
        }
    }
    w.set(3002, 70, 3002, "spawner");
    let r = play(&w);
    assert_eq!(*r.host.found.lock().unwrap(), Some(seed), "{}", r.host.lines.lock().unwrap().join("\n"));
}

#[test]
fn a_world_whose_dungeons_are_of_another_seed_gives_nothing() {
    let mut w = build(SEEDS[0], &Plan { huts: 4, temples: 4, treasures: 2, trials: 1, dungeons: 0 });
    let other = build(SEEDS[2], &Plan { huts: 0, temples: 0, treasures: 0, trials: 0, dungeons: 4 });
    w.blocks.extend(other.blocks);
    let r = play(&w);
    assert_eq!(*r.host.found.lock().unwrap(), None, "{}", r.host.lines.lock().unwrap().join("\n"));
}

#[test]
fn what_was_found_is_read_back_from_its_file() {
    use mod_seedcrackerx_continued::scx_save as save;
    let r = play(&build(SEEDS[1], &Plan { huts: 2, temples: 1, treasures: 1, trials: 1, dungeons: 2 }));
    let features = Features::new(MCVersion::latest());
    let lines: Vec<String> = r.storage.base_data().iter().filter_map(save::line).collect();
    assert_eq!(lines.len(), 7);
    let again: Vec<String> = lines.iter().map(|l| save::line(&save::read(l, &features).unwrap()).unwrap()).collect();
    assert_eq!(lines, again);
    assert!(save::read("nonsense", &features).is_none() && save::read("dungeon;a;b;c", &features).is_none());
    assert!(matches!(&*save::read("dungeon;1;-5;3", &features).unwrap().feature, Feature::Decorator(_)));
    assert_eq!(save::file_name("server", "play.example.com:25565/x"), "server_play.example.com_25565_x.txt");
}

#[test]
fn one_wrong_structure_does_not_hide_the_seed() {
    let seed = SEEDS[2];
    let r = play(&build(seed, &Plan { huts: 4, temples: 4, treasures: 2, trials: 2, dungeons: 5 }));
    let features = Features::new(MCVersion::latest());
    let host = Arc::new(TestHost::default());
    let storage = DataStorage::new(host.clone());
    let wrong = mod_seedcrackerx_continued::scx_feature::FeatureData::structure(features.structures().find(|f| f.name() == "shipwreck").unwrap(), 501, 502);
    let poke = |d| storage.add_base_data(d, Arc::new(|s: &DataStorage| s.get_time_machine().poke(s, None)));
    poke(wrong);
    for d in r.storage.base_data() {
        poke(d);
    }
    if let Some(t) = storage.tick() {
        t.join().unwrap();
    }
    assert_eq!(*host.found.lock().unwrap(), Some(seed), "{}", host.lines.lock().unwrap().join("\n"));
}

/// One visit to a world: opens its file, finds what is there, and gives the file back.
struct Visit {
    book: Book,
    storage: Arc<DataStorage>,
    host: Arc<TestHost>,
}

impl Visit {
    fn join(file: &str) -> Visit {
        let host = Arc::new(TestHost::default());
        let storage = DataStorage::new(host.clone());
        Visit { book: Book::open(file, &storage), storage, host }
    }

    fn find(&mut self, world: &World) {
        for d in play(world).storage.base_data() {
            self.storage.add_base_data(d, Arc::new(|s: &DataStorage| s.get_time_machine().poke(s, None)));
        }
        self.work();
    }

    fn work(&mut self) {
        while let Some(t) = self.storage.tick() {
            t.join().unwrap();
        }
        self.book.learn(&self.storage);
    }

    fn said(&self) -> String {
        self.host.lines.lock().unwrap().join("\n")
    }

    fn leave(mut self) -> Option<String> {
        self.book.save(&self.storage)
    }
}

#[test]
fn a_seed_is_remembered_and_a_reset_noticed() {
    let (old, new) = (SEEDS[0], SEEDS[2]);
    let plan = |n| Plan { huts: n, temples: n, treasures: 1, trials: 1, dungeons: 5 };

    // The first visit searches, and saves the seed.
    let mut first = Visit::join("");
    first.find(&build(old, &plan(4)));
    assert_eq!(first.book.known().map(|k| k.0), Some(old), "{}", first.said());
    let file = first.leave().unwrap();
    assert!(file.contains(&format!("seed;{old}\n")), "{file}");

    // The second knows it at once and searches nothing, whatever it finds.
    let mut second = Visit::join(&file);
    assert_eq!(second.book.known(), Some((old, 0, 0)));
    assert_eq!(second.book.check(&second.storage), Some(Verdict::Unsure));
    second.find(&build(old, &plan(4)));
    assert_eq!(second.said(), "");
    assert!(!second.book.stopped_fitting());
    assert_eq!(second.book.check(&second.storage), Some(Verdict::Same));
    assert_eq!(second.leave(), None, "nothing new to save");

    // The server was reset: that is noticed, told once, and nothing changes until the player asks.
    let mut third = Visit::join(&file);
    third.find(&build(new, &plan(4)));
    assert!(third.book.stopped_fitting());
    assert!(!third.book.stopped_fitting());
    assert_eq!(third.book.known().map(|k| k.0), Some(old));
    // `seed check` drops the old seed and finds the new one with what is there already.
    assert_eq!(third.book.check(&third.storage), Some(Verdict::Changed));
    assert_eq!(third.book.known(), None);
    third.work();
    assert_eq!(third.book.known().map(|k| k.0), Some(new), "{}", third.said());
    let file = third.leave().unwrap();
    assert!(file.contains(&format!("seed;{new}\n")) && !file.contains(&old.to_string()), "{file}");
    // Nothing of the old world is left in the file.
    let features = Features::new(MCVersion::latest());
    assert!(file.lines().filter_map(|l| save::read(l, &features)).all(|d| known::fits(&d, new)), "{file}");
}

#[test]
fn one_or_two_odd_finds_do_not_put_a_seed_in_doubt() {
    let mut visit = Visit::join(&known::line(SEEDS[0]));
    let mut finds = play(&build(SEEDS[0], &Plan { huts: 2, temples: 1, treasures: 0, trials: 0, dungeons: 2 })).storage.base_data();
    finds.extend(play(&build(SEEDS[1], &Plan { huts: 0, temples: 0, treasures: 0, trials: 0, dungeons: 2 })).storage.base_data());
    for d in finds {
        visit.storage.add_base_data(d, Arc::new(|_: &DataStorage| {}));
    }
    visit.work();
    assert!(!visit.book.stopped_fitting());
    assert_eq!(visit.book.check(&visit.storage), Some(Verdict::Same));
}

#[test]
fn a_file_of_an_older_version_still_opens() {
    let visit = Visit::join("shipwreck;-8;90\ndungeon;-106;-8;-44\n\n");
    assert_eq!((visit.book.known(), visit.book.earlier), (None, 2));
    assert_eq!(visit.book.finds(&Features::new(MCVersion::latest())).len(), 2);
}

/// What is saved for a server is of the world being played when its dungeons are still there.
#[test]
fn saved_dungeons_tell_whether_it_is_the_same_world() {
    use known::Verdict::{Changed, Same, Unsure};
    let file = "dungeon;5201;0;24450\ndungeon;5208;-22;24168\ndungeon;5257;-5;24204\ndungeon;-3;-5;-20\nshipwreck;3;4\n";
    let chunks = [(5201 >> 4, 24450 >> 4), (5208 >> 4, 24168 >> 4), (5257 >> 4, 24204 >> 4), (-1, -2)];
    let open = || Visit::join(file).book;
    let told = |there: &[bool]| {
        let mut b = open();
        b.visit.read((0, 0), false, 0);
        for (c, t) in chunks.iter().zip(there) {
            b.visit.read(*c, *t, 10);
        }
        b.visit.news(200)
    };
    assert_eq!(told(&[]), None);
    assert_eq!(told(&[true]), None);
    assert_eq!(told(&[true, true]), Some(Same));
    assert_eq!(told(&[false, false]), None);
    assert_eq!(told(&[false, false, false]), Some(Changed));
    assert_eq!(told(&[true, true, true, false]), Some(Same));
    assert_eq!(told(&[true, false, false, false]), Some(Changed));
    // A spawner that comes a moment after its chunk counts, one broken later too, and it is said once.
    let mut b = open();
    for c in chunks {
        b.visit.read(c, false, 10);
    }
    assert_eq!(b.visit.verdict(50), Unsure);
    for c in chunks {
        b.visit.read(c, true, 60);
        b.visit.read(c, false, 70);
    }
    assert_eq!(b.visit.news(900), Some(Same));
    assert_eq!(b.visit.news(901), None);
    // With a seed known, the seed is what counts.
    let mut b = Visit::join(&format!("{file}seed;5\n")).book;
    for c in chunks {
        b.visit.read(c, false, 10);
    }
    assert_eq!(b.visit.news(900), None);
}

/// Starting fresh keeps what this visit found, also after the old finds were taken in.
#[test]
fn starting_fresh_drops_only_the_old_finds() {
    let mut v = Visit::join("dungeon;5201;0;24450\ndungeon;5208;-22;24168\n");
    let add = |v: &Visit, line: &str| {
        let d = save::read(line, &Features::new(MCVersion::latest())).unwrap();
        v.storage.add_base_data(d, Arc::new(|_: &DataStorage| {}));
    };
    add(&v, "dungeon;5201;0;24450");
    add(&v, "dungeon;9;20;30");
    v.work();
    v.book.save(&v.storage);
    assert_eq!(v.book.fresh(&v.storage), 1);
    v.work();
    assert_eq!(v.book.save(&v.storage).as_deref(), Some("dungeon;9;20;30\n"));
    assert_eq!(v.storage.base_data().len(), 1);
}

/// A busy server: many dungeons, and one in six of them changed. The right seed still comes out; dungeons placed by other seeds
/// give none, and that is said once.
#[test]
fn many_dungeons_with_some_changed_still_give_the_seed() {
    let features = Features::new(MCVersion::latest());
    let seed = SEEDS[2];
    let structures = play(&build(seed, &Plan { huts: 4, temples: 4, treasures: 2, trials: 1, dungeons: 0 })).storage.base_data();
    for (placed_by, found) in [(seed, Some(seed)), (SEEDS[0], None)] {
        let mut v = Visit::join("");
        let add = |v: &Visit, d| v.storage.add_base_data(d, Arc::new(|s: &DataStorage| s.get_time_machine().poke(s, None)));
        structures.iter().for_each(|d| {
            add(&v, d.clone());
        });
        let mut dungeons = (0..200).map(|i| {
            let deep = i % 3 != 0;
            let at = dungeon(placed_by, 300 + i * 2, 40 + i % 7, deep);
            let y = if i % 6 == 0 { at.y ^ 1 } else { at.y };
            save::read(&format!("dungeon;{};{y};{}", at.x, at.z), &features).unwrap()
        });
        dungeons.by_ref().take(168).for_each(|d| {
            add(&v, d);
        });
        v.work();
        // More dungeons start the search again.
        dungeons.for_each(|d| {
            add(&v, d);
            v.work();
        });
        assert_eq!(*v.host.found.lock().unwrap(), found, "{}", v.said());
        assert_eq!(v.said().matches("changes its seeds").count(), usize::from(found.is_none()), "{}", v.said());
    }
}
