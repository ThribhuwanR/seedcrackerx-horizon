# Credits

This mod stands on other people's work. **Most of the logic comes from SeedCrackerX and the SeedFinding libraries**, by way of a
port to Rust that was there before this one. On top of that is a good part of our own. By lines, about two thirds of the mod's code are
from that port and about one third is new here.

Thank you to everyone in the first two sections. Without them there would be nothing here to improve.

## 1. The original: SeedCrackerX and SeedFinding

[SeedCrackerX](https://github.com/19MisterX98/SeedcrackerX) is by 19MisterX98 and its contributors, and grew out of
[SeedCracker](https://github.com/KaptainWutax/SeedCracker) by KaptainWutax. The [SeedFinding](https://github.com/SeedFinding) libraries
are by KaptainWutax, Neil and Matthew Bolan.

What this mod owes them:

- the idea: a world's seed can be worked out from where its structures and dungeons are;
- how each structure is recognised from its blocks, and which block its position is read from;
- how the game places structures and dungeons: their spacing, salts and random numbers;
- starting with the lowest bits of the seed, and only then searching the rest;
- outlining what was found, and the `/seedcracker` command.

## 2. The first port to Horizon

[horizon-seedcrackerx](https://github.com/luhnox/horizon-seedcrackerx) by luhnox turned that Java into Rust, and checked it against
the Java libraries. This mod started from its version 0.2.3. These parts are still wholly or mostly luhnox's port:

- `core/`: random numbers, seeds, versions and biomes;
- `feature/`: where structures and dungeons can be;
- `finder/`: how they are recognised;
- `cracker/storage.rs` and `cracker/data.rs`: what was found.

The comparison with the Java libraries in `tests/java_diff.rs` is from there too.

## 3. What is new here

| What | Where |
|---|---|
| **Finding the seed on 26.4.** Servers no longer send the hash of the seed, which the last step needed. Dungeons take its place. | `cracker/time_machine.rs` |
| **A new structure search.** Every kind of structure counts from the start, about four are enough, and one that was changed does not stop it. | `cracker/lift.rs` |
| **Remembering seeds.** A found seed is saved for each world and server. A reset is noticed, and `/seedcracker seed check` starts over. | `game/known.rs` |
| **Reading the world without slowing the game.** Only chunks that may hold something are copied, nearest first, within a small part of each tick. | `game/scanner.rs`, `game/snapshot.rs`, `threads.rs` |
| **Saying what is missing.** The chat tells which finds are still needed. | `game/wait.rs` |
| **The mod itself:** settings, commands, outlines that fade with distance, made for Horizon's public mod API without mixins. | `game/session.rs`, `commands.rs`, `lib.rs` |
| **A fix to the port's random numbers.** Before it, no dungeon matched its seed. | `core/worldgen_random.rs` |
| **Damaged trial chambers are found**, with glow lichen or a dungeon in them. | `finder/piece.rs` |
| **Tests** with whole worlds made from a known seed, and a daily check against the newest Horizon. | `tests/`, `.github/workflows/` |

This part is by ThribhuwanR, who decided what the mod should do and tested it in the game, and was written with Claude, Anthropic's
AI.

## Not official

This is not an official SeedCrackerX release, and its authors have not reviewed or endorsed it. Please report problems with this mod
here, not to them. Their official versions are on [their GitHub page](https://github.com/19MisterX98/SeedcrackerX).

## Licence

Since 0.5.1 the mod is under the GNU GPL, version 3 or later (`LICENSE`). What comes from the originals stays under their MIT licence;
`NOTICE.md` has its text and the copyright notice of each.
