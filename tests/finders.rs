// The finders against a made-up world: a structure's blocks are put in the world where the structure would be, a chunk is
// handed to the finder, and the data it gives the storage must be the structure's.
use mod_seedcrackerx_continued::scx_cracker_data::Host;
use mod_seedcrackerx_continued::scx_cracker_storage::DataStorage;
use mod_seedcrackerx_continued::scx_dimension::Dimension;
use mod_seedcrackerx_continued::scx_feature::{Detail, Feature};
use mod_seedcrackerx_continued::scx_features::Features;
use mod_seedcrackerx_continued::scx_finder::{Finder, FinderContext, SearchPositions, TRIAL_CHAMBERS_SIZE};
use mod_seedcrackerx_continued::scx_finder_piece::{PieceFinder, PieceKind};
use mod_seedcrackerx_continued::scx_finder_structures as dsl;
use mod_seedcrackerx_continued::scx_finders::{BuriedTreasureFinder, IglooFinder, ShipwreckFinder, TempleFinder, TrialChambersFinder};
use mod_seedcrackerx_continued::scx_level::{BlockPos, ChunkPos, Direction, Level};
use mod_seedcrackerx_continued::scx_version::MCVersion;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

struct NoHost;

impl Host for NoHost {
    fn tell(&self, _: &str) {}
    fn debug(&self, _: &str) {}
    fn print_seed(&self, _: &str, _: i64) {}
    fn version(&self) -> MCVersion {
        MCVersion::latest()
    }
    fn world_seed_found(&self, _: i64) {}
}

/// A world of the blocks put in it, air everywhere else, the same biome everywhere.
struct MockLevel {
    dimension: Dimension,
    biome: &'static str,
    blocks: Mutex<HashMap<(i32, i32, i32), &'static str>>,
    properties: Mutex<HashMap<(i32, i32, i32, &'static str), &'static str>>,
}

impl MockLevel {
    fn new(dimension: Dimension, biome: &'static str) -> MockLevel {
        MockLevel { dimension, biome, blocks: Mutex::default(), properties: Mutex::default() }
    }

    fn set(&self, x: i32, y: i32, z: i32, block: &'static str) {
        self.blocks.lock().unwrap().insert((x, y, z), block);
    }

    fn set_property(&self, x: i32, y: i32, z: i32, name: &'static str, value: &'static str) {
        self.properties.lock().unwrap().insert((x, y, z, name), value);
    }
}

impl Level for MockLevel {
    fn dimension(&self) -> Dimension {
        self.dimension
    }
    fn block(&self, x: i32, y: i32, z: i32) -> &'static str {
        self.blocks.lock().unwrap().get(&(x, y, z)).copied().unwrap_or("air")
    }
    fn property(&self, x: i32, y: i32, z: i32, name: &str) -> Option<&'static str> {
        self.properties.lock().unwrap().iter().find(|((px, py, pz, n), _)| (*px, *py, *pz) == (x, y, z) && *n == name).map(|(_, v)| *v)
    }
    fn has_block_entity(&self, x: i32, y: i32, z: i32, _kind: &str) -> bool {
        matches!(self.block(x, y, z), "chest" | "spawner")
    }
    fn block_in_tag(&self, _: i32, _: i32, _: i32, _: &str) -> bool {
        false
    }
    fn noise_biome(&self, _: i32, _: i32, _: i32) -> &'static str {
        self.biome
    }
    fn biome(&self, _: i32, _: i32, _: i32) -> &'static str {
        self.biome
    }
    fn world_surface_height(&self, _: i32, _: i32) -> i32 {
        64
    }
    fn is_chunk_loaded(&self, _: i32, _: i32) -> bool {
        true
    }
}

fn context() -> FinderContext {
    let features = Features::new(MCVersion::latest());
    FinderContext {
        features: Arc::new(features),
        search: Arc::new(SearchPositions::reload_height(-64, 320)),
        storage: DataStorage::new(Arc::new(NoHost)),
    }
}

fn stored(ctx: &FinderContext) -> Vec<(i32, i32, &'static str)> {
    ctx.storage.base_seed_data.lock().unwrap().dump();
    ctx.storage.base_data().iter().map(|d| (d.chunk_x, d.chunk_z, d.feature.name())).collect()
}

/// Puts a piece's blocks in the world with its centre at `center`.
fn place(level: &MockLevel, piece: &PieceFinder, center: BlockPos) {
    for (key, block) in piece.blocks() {
        let p = center.offset_pos(*key);
        level.set(p.x, p.y, p.z, block);
    }
}

fn piece_of(kind: PieceKind, d: Direction, size: [i32; 3], build: fn(&mut PieceFinder)) -> PieceFinder {
    let mut p = PieceFinder::new(kind, Some(d), size);
    build(&mut p);
    p
}

#[test]
fn a_buried_treasure_is_a_chest_in_stone_at_the_middle_of_a_beach_chunk() {
    let ctx = context();
    let level = MockLevel::new(Dimension::Overworld, "beach");
    let chunk = ChunkPos::new(3, -2);
    level.set(chunk.x * 16 + 9, 40, chunk.z * 16 + 9, "chest");
    level.set(chunk.x * 16 + 9, 39, chunk.z * 16 + 9, "sandstone");
    let mut finders = BuriedTreasureFinder::create(&ctx, &level, chunk);
    let found = finders[0].find_in_chunk(&ctx, &level);
    assert_eq!(found, vec![BlockPos::new(chunk.x * 16 + 9, 40, chunk.z * 16 + 9)]);
    assert_eq!(stored(&ctx), vec![(3, -2, "buried_treasure")]);
    assert!(!finders[0].is_useless());

    // A chest in the water, on a block that is not stone, or in a chunk of another biome, is not one.
    let ctx = context();
    level.set_property(chunk.x * 16 + 9, 40, chunk.z * 16 + 9, "waterlogged", "true");
    assert!(BuriedTreasureFinder::create(&ctx, &level, chunk)[0].find_in_chunk(&ctx, &level).is_empty());
    let desert = MockLevel::new(Dimension::Overworld, "desert");
    desert.set(chunk.x * 16 + 9, 40, chunk.z * 16 + 9, "chest");
    desert.set(chunk.x * 16 + 9, 39, chunk.z * 16 + 9, "sandstone");
    assert!(BuriedTreasureFinder::create(&ctx, &desert, chunk)[0].find_in_chunk(&ctx, &desert).is_empty());
    assert!(stored(&ctx).is_empty());
}



#[test]
fn every_temple_is_found_whichever_way_it_faces() {
    for (name, size, build, finder) in [
        ("desert_pyramid", [21, 15, 21], dsl::desert_pyramid as fn(&mut PieceFinder), TempleFinder::create_desert_pyramid as fn(&FinderContext, &dyn Level, ChunkPos) -> Vec<Box<dyn Finder>>),
        ("jungle_pyramid", [12, 10, 15], dsl::jungle_pyramid, TempleFinder::create_jungle_pyramid),
        ("swamp_hut", [7, 7, 9], dsl::swamp_hut, TempleFinder::create_swamp_hut),
    ] {
        let biome = match name {
            "desert_pyramid" => "desert",
            "jungle_pyramid" => "jungle",
            _ => "swamp",
        };
        for d in Direction::HORIZONTAL {
            let ctx = context();
            let level = MockLevel::new(Dimension::Overworld, biome);
            let chunk = ChunkPos::new(-7, 12);
            let center = BlockPos::new(chunk.x * 16, 70, chunk.z * 16);
            place(&level, &piece_of(PieceKind::Piece, d, size, build), center);
            let mut found = Vec::new();
            for mut f in finder(&ctx, &level, chunk) {
                found.extend(f.find_in_chunk(&ctx, &level));
            }
            assert!(found.contains(&center), "{name} facing {d:?}: {found:?}");
            let data = stored(&ctx);
            assert!(data.contains(&(-7, 12, name)), "{name} facing {d:?}: {data:?}");
        }
    }
}

#[test]
fn an_igloo_and_a_trial_chamber_are_found_in_each_orientation() {
    for d in Direction::HORIZONTAL {
        let ctx = context();
        let level = MockLevel::new(Dimension::Overworld, "snowy_plains");
        let chunk = ChunkPos::new(4, 4);
        let piece = piece_of(PieceKind::Jigsaw, d, [7, 5, 8], dsl::igloo);
        // A jigsaw piece is found where its search position puts it: a chunk corner moved by the rotation point.
        let search = ctx.search.igloo[&d].first().copied().unwrap();
        let center = BlockPos::new(chunk.x * 16 + search.x, 60, chunk.z * 16 + search.z);
        place(&level, &piece, center);
        let mut found = Vec::new();
        for mut f in IglooFinder::create(&ctx, &level, chunk) {
            found.extend(f.find_in_chunk(&ctx, &level));
        }
        assert!(found.contains(&center), "igloo {d:?}: {found:?}");
        assert!(stored(&ctx).contains(&(4, 4, "igloo")));
    }
    let ctx = context();
    let level = MockLevel::new(Dimension::Overworld, "plains");
    let chunk = ChunkPos::new(-3, -3);
    let piece = piece_of(PieceKind::Jigsaw, Direction::North, [19, 20, 19], dsl::trial_chambers_end1);
    place(&level, &piece, BlockPos::new(chunk.x * 16, 0, chunk.z * 16));
    let mut found = Vec::new();
    for mut f in TrialChambersFinder::create(&ctx, &level, chunk) {
        found.extend(f.find_in_chunk(&ctx, &level));
    }
    assert!(!found.is_empty());
    assert!(stored(&ctx).contains(&(-3, -3, "trial_chambers")));
}

#[test]
fn a_shipwreck_is_not_a_chest_in_the_open() {
    let ctx = context();
    let level = MockLevel::new(Dimension::Overworld, "ocean");
    let chunk = ChunkPos::new(1, 1);
    level.set(20, 50, 20, "chest");
    level.set_property(20, 50, 20, "type", "single");
    level.set_property(20, 50, 20, "facing", "north");
    let mut found = 0;
    for mut f in ShipwreckFinder::create(&ctx, &level, chunk) {
        found += f.find_in_chunk(&ctx, &level).len();
    }
    // A chest with no wreck around it: no stairs, no trapdoors, so no known layout and nothing stored.
    assert_eq!(found, 0);
    assert!(stored(&ctx).is_empty());
    let _ = Detail::Region;
    let _ = Feature::Structure;
}




/// A development helper: the blocks of a pyramid the game generated (HORIZON_PYRAMID_BLOCKS, from horizon-ctl blocks) against
/// what the finder expects for each facing at the given origin.
#[test]
#[ignore]
fn pyramid_of_the_game_against_the_finder() {
    let Ok(path) = std::env::var("HORIZON_PYRAMID_BLOCKS") else { return };
    let text = std::fs::read_to_string(path).unwrap();
    let mut world: HashMap<(i32, i32, i32), String> = HashMap::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() == 4 {
            world.insert((f[0].parse().unwrap(), f[1].parse().unwrap(), f[2].parse().unwrap()), f[3].to_owned());
        }
    }
    let origin = (-2464, 70, 1664);
    for d in Direction::HORIZONTAL {
        let piece = piece_of(PieceKind::Piece, d, [21, 15, 21], dsl::desert_pyramid);
        let mut bad = 0;
        let mut shown = Vec::new();
        for (key, block) in piece.blocks() {
            let p = (origin.0 + key.x, origin.1 + key.y, origin.2 + key.z);
            let actual = world.get(&p).map(String::as_str).unwrap_or("air");
            if actual != *block {
                bad += 1;
                if shown.len() < 12 {
                    shown.push(format!("{key:?} expects {block} has {actual}"));
                }
            }
        }
        println!("{d:?}: {} blocks expected, {bad} differ {shown:#?}", piece.blocks().len());
    }
}

#[test]
fn a_pyramid_is_known_by_the_star_in_its_floor_alone() {
    let ctx = context();
    let level = MockLevel::new(Dimension::Overworld, "desert");
    let chunk = ChunkPos::new(-7, 12);
    let center = BlockPos::new(chunk.x * 16, 70, chunk.z * 16);
    let piece = piece_of(PieceKind::Piece, Direction::West, [21, 15, 21], dsl::desert_pyramid);
    place(&level, &piece, center);
    // Whatever stands on it or was built around it.
    level.set(center.x + 10, center.y + 1, center.z + 10, "short_dry_grass");
    level.set(center.x + 2, center.y + 4, center.z + 2, "stone");
    let find = || TempleFinder::create_desert_pyramid(&ctx, &level, chunk).into_iter().flat_map(|mut f| f.find_in_chunk(&ctx, &level)).any(|p| p == center);
    assert!(find());
    // One block of the star gone: no longer sure.
    level.set(center.x + 13, center.y, center.z + 10, "sand");
    assert!(!find());
}

#[test]
fn a_look_alike_is_not_a_temple() {
    type Create = fn(&FinderContext, &dyn Level, ChunkPos) -> Vec<Box<dyn Finder>>;
    let all: [(&str, [i32; 3], fn(&mut PieceFinder), Create); 3] = [
        ("desert", [21, 15, 21], dsl::desert_pyramid, TempleFinder::create_desert_pyramid),
        ("jungle", [12, 10, 15], dsl::jungle_pyramid, TempleFinder::create_jungle_pyramid),
        ("swamp", [7, 7, 9], dsl::swamp_hut, TempleFinder::create_swamp_hut),
    ];
    let chunk = ChunkPos::new(5, -9);
    let at = BlockPos::new(chunk.x * 16, 70, chunk.z * 16);
    let count = |level: &MockLevel, create: Create| {
        let ctx = context();
        // The chunks round it too: a structure must not be put down to a neighbour.
        for (dx, dz) in (-2..=2).flat_map(|x| (-2..=2).map(move |z| (x, z))) {
            create(&ctx, level, ChunkPos::new(chunk.x + dx, chunk.z + dz)).iter_mut().for_each(|f| drop(f.find_in_chunk(&ctx, level)));
        }
        stored(&ctx)
    };
    for (biome, size, build, create) in all {
        for d in Direction::HORIZONTAL {
            let piece = piece_of(PieceKind::Piece, d, size, build);
            let real = MockLevel::new(Dimension::Overworld, biome);
            place(&real, &piece, at);
            assert_eq!(count(&real, create).iter().map(|s| (s.0, s.1)).collect::<Vec<_>>(), vec![(5, -9)], "{biome} {d:?}");
            // Built one block off, or in another biome.
            for (dx, dz) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
                let moved = MockLevel::new(Dimension::Overworld, biome);
                place(&moved, &piece, at.offset(dx, 0, dz));
                assert!(count(&moved, create).is_empty(), "{biome} {d:?} moved {dx} {dz}");
            }
            let elsewhere = MockLevel::new(Dimension::Overworld, "plains");
            place(&elsewhere, &piece, at);
            assert!(count(&elsewhere, create).is_empty());
            // Any one of its blocks missing.
            for (key, _) in piece.blocks() {
                let p = at.offset_pos(*key);
                let broken = MockLevel::new(Dimension::Overworld, biome);
                place(&broken, &piece, at);
                broken.set(p.x, p.y, p.z, "dirt");
                assert!(count(&broken, create).is_empty(), "{biome} {d:?} without {key:?}");
            }
        }
    }
    // A kitchen in a swamp: table, cauldron and planks in the very place a hut has them, and nothing else of a hut.
    let kitchen = MockLevel::new(Dimension::Overworld, "swamp");
    let hut = piece_of(PieceKind::Piece, Direction::North, [7, 7, 9], dsl::swamp_hut);
    for (key, block) in hut.blocks().iter().filter(|(_, b)| ["crafting_table", "cauldron", "spruce_planks"].contains(b)) {
        let p = at.offset_pos(*key);
        kitchen.set(p.x, p.y, p.z, block);
    }
    assert!(count(&kitchen, TempleFinder::create_swamp_hut).is_empty());
}

#[test]
fn a_plant_grown_over_an_air_cell_does_not_hide_a_structure() {
    let level = MockLevel::new(Dimension::Overworld, "desert");
    let mut piece = PieceFinder::new(PieceKind::Piece, Some(Direction::North), [2, 2, 2]);
    piece.add_block("sandstone", 0, 0, 0);
    piece.add_block("air", 0, 1, 0);
    piece.search_positions = Arc::new(vec![BlockPos::new(0, 70, 0)]);
    let center = BlockPos::new(0, 70, 0);
    place(&level, &piece, center);
    let air = center.offset_pos(piece.blocks().iter().find(|(_, b)| *b == "air").unwrap().0);
    for (block, found) in [("short_dry_grass", 1), ("stone", 0)] {
        level.set(air.x, air.y, air.z, block);
        assert_eq!(piece.find_in_chunk(&level, ChunkPos::new(0, 0)).len(), found, "{block}");
    }
}

#[test]
fn the_biomes_the_finders_ask_about_go_by_name() {
    use mod_seedcrackerx_continued::scx_biome::{biomes, is_ocean};
    use mod_seedcrackerx_continued::scx_level::biome_fixer_swap;
    for name in ["ocean", "deep_ocean", "warm_ocean", "lukewarm_ocean", "deep_lukewarm_ocean", "cold_ocean", "deep_cold_ocean", "frozen_ocean", "deep_frozen_ocean"] {
        assert!(is_ocean(biome_fixer_swap(name)), "{name}");
    }
    for name in ["beach", "river", "frozen_river", "plains", "desert", "swamp", "lush_caves", "sparse_jungle", "the_end"] {
        assert!(!is_ocean(biome_fixer_swap(name)), "{name}");
    }
    assert_eq!((biome_fixer_swap("mangrove_swamp"), biome_fixer_swap("snowy_plains"), biome_fixer_swap("lush_caves")), (biomes::SWAMP, biomes::SNOWY_TUNDRA, biomes::THE_VOID));
}

#[test]
fn a_trial_chamber_with_a_few_changed_blocks_is_still_found() {
    let find = |changed: usize| {
        let ctx = context();
        let level = MockLevel::new(Dimension::Overworld, "forest");
        let chunk = ChunkPos::new(4, -3);
        let piece = piece_of(PieceKind::Jigsaw, Direction::North, TRIAL_CHAMBERS_SIZE, dsl::trial_chambers_end2);
        let at = BlockPos::new(chunk.x * 16, -30, chunk.z * 16);
        place(&level, &piece, at);
        for (key, _) in piece.blocks().iter().step_by(7).take(changed) {
            let p = at.offset_pos(*key);
            level.set(p.x, p.y, p.z, "glow_lichen");
        }
        TrialChambersFinder::create(&ctx, &level, chunk).into_iter().map(|mut f| f.find_in_chunk(&ctx, &level).len()).sum::<usize>()
    };
    assert_eq!((find(0), find(20), find(100)), (1, 1, 0));
}
