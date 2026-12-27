# What changed

## 0.5.3 (not released yet)

- Fixed: a structure somebody built, found among the first few, could keep the seed from ever being found. When the dungeons don't
  agree with the structures, the search now tries without each structure in turn.
- Clearer chat: "290 possible structure seeds" is now "Narrowed it down to 290 candidates. The dungeons will show which one is right."

## 0.5.2 (27 December 2026)

- Desert temples, jungle temples and witch huts are recognised by a few telling blocks instead of their whole layout. One with
  other parts broken or built over is found now too.
- Removed the table of biome data the mod did not need.

## 0.5.1 (27 December 2026)

- Finds saved on an earlier visit are used by themselves once it is clear that this is still the same world.
- The chat says when a server looks like a different world than last time, and offers to start fresh (`/seedcracker data fresh`).
- Fixed: with many dungeons, a few changed ones could keep the seed from being found.
- Fixed: the chat was filled with "No seed fits". It is said once now, and says when a server may be changing its seeds.

## 0.5.0 (27 December 2026)

- New name: **SeedCrackerX Continued**. Horizon sees it as a new mod, so remove the old one. To keep saved seeds, rename the folder
  `horizon-mod-data/seedcrackerx` to `seedcrackerx_continued` while the game is closed.
- On servers, outlines are hidden behind blocks. Through walls still works in single player and worlds you host.

## 0.4.2 (26 December 2026)

- Easier on the PC: a search now keeps one processor thread busy, not two. **Seed search: Fast** in the settings brings the second one back.
- Uses less memory while exploring: about 5 MB at most, down from 7 MB.
- The README now says what the mod costs your PC.

## 0.4.1 (26 December 2026)

- Finds the seed almost twice as fast once it has enough.

## 0.4.0 (26 December 2026)

- Remembers the seed of each world and server, and shows it when you come back.
- Says so when a saved seed no longer fits, for example after a reset.
- New: `/seedcracker seed check`.

## 0.3.3 (25 December 2026)

- Shipwrecks and trial chambers near you are found much sooner.
- Finds trial chambers with a few changed blocks.
- `/seedcracker finder` lists what is looked for.

## 0.3.2 (25 December 2026)

- New structures still get outlines after the seed is found.

## 0.3.1 (25 December 2026)

- Every kind of structure counts from the start; about four are enough.
- Brighter outlines that fade with distance. New: `/seedcracker render distance`.

## 0.3.0 (25 December 2026)

- First version for Minecraft 26.4: finds the seed with structures and dungeons.
