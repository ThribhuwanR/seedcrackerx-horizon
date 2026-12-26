// Real terrain: chunks made by Horizon's own generator (its `world_probe chunk_dump`, which is checked against the Java game)
// from a known seed, handed to the scanner as the game would. Needs files made from the game's own data, so it is not run by
// default: SCX_STATES names the block states file, SCX_DUMPS a folder of `<seed>.txt` dumps with `<seed>.scan` beside each.
use mod_seedcrackerx_continued::scx_cracker_data::Host;
use mod_seedcrackerx_continued::scx_cracker_storage::DataStorage;
use mod_seedcrackerx_continued::scx_dimension::Dimension;
use mod_seedcrackerx_continued::scx_feature::Feature;
use mod_seedcrackerx_continued::scx_features::Features;
use mod_seedcrackerx_continued::scx_finder::{FinderContext, FinderControl, SearchPositions};
use mod_seedcrackerx_continued::scx_scanner::{bit, Message, Scanner, Setup, SIGNATURES};
use mod_seedcrackerx_continued::scx_snapshot::{Chunk, Section};
use mod_seedcrackerx_continued::scx_version::MCVersion;
use mod_seedcrackerx_continued::scx_wait::Progress;
use mod_seedcrackerx_continued::scx_worldgen_random::WorldgenRandom;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{BufRead, BufReader};
use std::sync::atomic::AtomicUsize;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct TestHost(Mutex<Vec<String>>, Mutex<Option<i64>>);

impl Host for TestHost {
    fn tell(&self, m: &str) {
        self.0.lock().unwrap().push(m.to_owned());
    }
    fn debug(&self, _: &str) {}
    fn print_seed(&self, m: &str, seed: i64) {
        self.tell(&m.replace("${SEED}", &seed.to_string()));
    }
    fn version(&self) -> MCVersion {
        MCVersion::latest()
    }
    fn world_seed_found(&self, seed: i64) {
        *self.1.lock().unwrap() = Some(seed);
    }
}

type Raw = (Vec<u16>, Vec<String>);

fn finish(rows: &Raw, min_y: i32, states: &[String]) -> Chunk {
    let sections = (0..rows.0.len() / 4096)
        .map(|s| {
            let (mut slots, mut palette, mut blocks) = (HashMap::new(), Vec::new(), Vec::with_capacity(4096));
            for id in &rows.0[s * 4096..(s + 1) * 4096] {
                blocks.push(*slots.entry(*id).or_insert_with(|| {
                    palette.push(states[*id as usize].clone());
                    palette.len() as u16 - 1
                }));
            }
            let names = &rows.1[s * 64..(s + 1) * 64];
            let mut biomes: Vec<String> = Vec::new();
            let cells: Vec<u8> = names
                .iter()
                .map(|n| {
                    biomes.iter().position(|b| b == n).unwrap_or_else(|| {
                        biomes.push(n.clone());
                        biomes.len() - 1
                    }) as u8
                })
                .collect();
            Section::new(&palette, &blocks, &biomes, &cells)
        })
        .collect();
    Chunk { min_section: min_y >> 4, sections }
}

pub fn read(path: &std::path::Path, states: &[String]) -> BTreeMap<(i32, i32), Chunk> {
    let mut out = BTreeMap::new();
    let mut now: Option<((i32, i32), Raw)> = None;
    for line in BufReader::new(std::fs::File::open(path).unwrap()).lines() {
        let line = line.unwrap();
        let mut w = line.split(' ');
        match w.next() {
            Some("chunk") => {
                if let Some((pos, raw)) = now.take() {
                    out.entry(pos).or_insert_with(|| finish(&raw, -64, states));
                }
                now = Some(((w.next().unwrap().parse().unwrap(), w.next().unwrap().parse().unwrap()), Raw::default()));
            }
            Some("q") => now.as_mut().unwrap().1 .1.extend(w.skip(1).map(str::to_owned)),
            Some("y") => now.as_mut().unwrap().1 .0.extend(w.skip(1).map(|v| v.parse::<u16>().unwrap())),
            _ => {}
        }
    }
    if let Some((pos, raw)) = now {
        out.entry(pos).or_insert_with(|| finish(&raw, -64, states));
    }
    out
}

#[test]
#[ignore = "needs chunks generated from the game's data"]
fn the_seed_of_generated_terrain_is_found() {
    let states: Vec<String> = std::fs::read_to_string(std::env::var("SCX_STATES").unwrap()).unwrap().lines().map(str::to_owned).collect();
    let mut failed = Vec::new();
    let mut files: Vec<_> = std::fs::read_dir(std::env::var("SCX_DUMPS").unwrap()).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "txt")).collect();
    files.sort();
    for file in files {
        let seed: i64 = file.file_stem().unwrap().to_str().unwrap().parse().unwrap();
        let world = read(&file, &states);
        let host = Arc::new(TestHost::default());
        let storage = DataStorage::new(host.clone());
        let mut scanner = Scanner::new(Setup {
            dimension: Dimension::Overworld,
            context: Arc::new(FinderContext { features: Arc::new(Features::new(MCVersion::latest())), search: Arc::new(SearchPositions::reload_height(-64, 320)), storage: storage.clone() }),
            control: Arc::<FinderControl>::default(),
            enabled: Arc::new(AtomicUsize::new(usize::MAX)),
        });
        let now = Instant::now();
        let positions: BTreeSet<(i32, i32)> = world.keys().copied().collect();
        for (pos, chunk) in &world {
            let kinds = SIGNATURES.iter().filter(|(_, b)| chunk.may_hold(&[b])).fold(0, |k, (t, _)| k | bit(*t));
            scanner.take(Message::Came(*pos, kinds), now);
        }
        let (mut copies, mut held, mut busy) = (0, 0, Duration::ZERO);
        loop {
            let t = Instant::now();
            let (asks, more) = scanner.step(now, 32);
            busy += t.elapsed();
            held = held.max(scanner.held().1);
            for pos in asks {
                copies += 1;
                let chunk = world[&pos].clone();
                scanner.take(Message::Copy(pos, Some(chunk)), now);
            }
            if !more {
                break;
            }
        }
        let started = Instant::now();
        if let Some(t) = storage.tick() {
            t.join().unwrap();
        }
        let search = started.elapsed();
        let data = storage.base_data();
        println!("\n== {seed}: {} chunks, {copies} copied, {} scanned in {busy:.2?} ({:.2?} each), at most {} KB held, search {search:.1?}", positions.len(), scanner.scans, busy / scanner.scans.max(1) as u32, held / 1024);
        // The structures of the generator against the ones found, where all of the 5x5 chunks round a start were given.
        let scan = std::fs::read_to_string(file.with_extension("scan")).unwrap();
        let mut table: BTreeMap<&str, (usize, usize, Vec<(i32, i32)>)> = BTreeMap::new();
        let found: BTreeSet<(String, i32, i32)> = data.iter().filter(|d| matches!(&*d.feature, Feature::Structure(_))).map(|d| (d.feature.name().to_owned(), d.chunk_x, d.chunk_z)).collect();
        let mut real = BTreeSet::new();
        for line in scan.lines() {
            let w: Vec<&str> = line.split(' ').collect();
            let name = match w[1].trim_start_matches("minecraft:") {
                "shipwreck_beached" => "shipwreck",
                "jungle_pyramid" => "jungle_pyramid",
                "pillager_outpost" => "pillager_outpost",
                n => n,
            };
            let (x, z): (i32, i32) = (w[2].parse().unwrap(), w[3].parse().unwrap());
            real.insert((name.to_owned(), x, z));
            if (-2..=2).all(|dx| (-2..=2).all(|dz| positions.contains(&(x + dx, z + dz)))) {
                let e = table.entry(name).or_default();
                e.0 += 1;
                if found.contains(&(name.to_owned(), x, z)) { e.1 += 1 } else { e.2.push((x, z)) }
            }
        }
        for (name, (all, hit, missed)) in &table {
            if ["mineshaft", "ruined", "village", "ocean_ruin", "abandoned", "trail", "stronghold", "ancient"].iter().all(|s| !name.starts_with(s)) {
                println!("   {name}: {hit} of {all}{}", if missed.is_empty() { String::new() } else { format!(", missed {missed:?}") });
            }
        }
        let wrong: Vec<_> = found.iter().filter(|f| !real.contains(*f)).collect();
        println!("   found but not there: {wrong:?}");
        let mut rand = WorldgenRandom::new(0);
        let dungeons: Vec<_> = data.iter().filter(|d| matches!(&*d.feature, Feature::Decorator(_))).collect();
        println!("   dungeons: {}, {} where the seed puts them", dungeons.len(), dungeons.iter().filter(|d| d.test_start_world(seed, &mut rand)).count());
        if std::env::var_os("SCX_PRINT").is_some() {
            for d in &dungeons {
                println!("     {}", mod_seedcrackerx_continued::scx_save::line(d).unwrap());
            }
        }
        let p = Progress::of(&storage);
        println!("   {} -> {:?}", p.next(), p.confirmed);
        for l in host.0.lock().unwrap().iter() {
            println!("     {l}");
        }
        if *host.1.lock().unwrap() != Some(seed) || !wrong.is_empty() {
            failed.push(seed);
        }
    }
    assert!(failed.is_empty(), "not found: {failed:?}");
}
