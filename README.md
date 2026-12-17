# M748L Cart Library

The **M748L** keeps the cart files and the playlists of the Ward-Beck XTM. This repo also holds the engine of the CARTS
bucket in the Audio Tap.

- The XTM shows the M748L first in the CARTS bucket, two modules wide (**PLAYOUT → CARTS**). Each list and name is on
  red dot matrix.
- It keeps the playlists that the [PL400](https://github.com/WardBeckSystems/PL400.WBSps.ca) cart players play.
- The Audio Tap holds the library and the playlists, and plays the carts (crate `wbs-carts`, `/api/carts`).
- The user asked for it (user, 2026-12-06: "I would like a library module manager", "this handles the save and the
  playlists all in the dot matrix style").

## Controls

| Group | What it does |
|---|---|
| PLAYLIST | The playlist on a red screen. A click shows the list of playlists. BACK / NEXT step through them. **SAVE** keeps each playlist (on while some changes are not kept). **SAVE AS** names a copy on the dot keyboard. **DELETE**, pushed two times in 3 s, removes the playlist. |
| LIBRARY | The files in the library folder, one red line each. The picked file is green. ◀ ▶ change the page. **ADD** puts the picked file at the end of the playlist. **RESCAN** reads the folder again. |
| TRACKS | The playlist in order, with its place before each name: PL400 #1 plays 1-4, #2 plays 5-8 … ◀ ▶ change the page. **UP** / **DOWN** move the picked track. **REMOVE** takes it out. |

## How to use

Put your audio files in `~/Music/Carts` on the computer of the Audio Tap. Open **PLAYOUT → CARTS** in the XTM.

- The playlist fills the carts in order. Track 1 goes to the first cart of PL400 #1.
- **SAVE** is on while the playlist has changes that are not kept. Push it before you stop the Tap.
- **DELETE** needs two pushes. The last playlist cannot be deleted.

## Build with it

[rust/examples/use_it.rs](rust/examples/use_it.rs) reads a folder and puts its first file on a cart. Run it in the
checkout of the Audio Tap:

```sh
WBS_CARTS_DIR=/path/to/audio cargo run -p wbs-carts --example use_it
```

## Reuse it

- **From another program:** call `/api/carts` of the Audio Tap. The calls are in [API](#api).
- **In another Tap build:** `wbs_carts::plug()` adds the routes, the devices and the players to the host.
- **In Rust, without a host:** `status()` gives the state, and `post()` takes the same body as `POST /api/carts`. Only
  `start()` opens the flows.
- **The face:** `libraryHtml`, `paintLibrary` and `libraryClick` in [web/LIBRARY.ts](web/LIBRARY.ts) need the shell of the XTM
  (dot matrix, menus, the client of `/api/carts`).

## The engine in the Tap

- The library folder is `~/Music/Carts` (or `WBS_CARTS_DIR`). The Tap reads it at the start and on RESCAN.
- It plays WAV, AIFF, FLAC, MP3, AAC / M4A, ALAC and Ogg Vorbis (symphonia). It decodes each file into memory at
  48 kHz stereo when a cart takes it.
- The playlists are in `carts.json`, next to the log of the Tap. A playlist pick, SAVE, SAVE AS and DELETE write it.
- Each PL400 is one stereo 48 kHz MXL flow, `wbs-carts-pl400-<n>`: its four carts added together.

## API

```
GET  /api/carts  {running, dir, library: [{path, name, secs}], playlists: [name], current, dirty, tracks: [path],
                  modules: [{flow, offset, carts: [{track, name, secs, pos_s, playing, loop, ready, error}]}], error}
POST /api/carts  {"play": [m, c]} (start / stop)   {"loop": [m, c]}   {"screw": m}   {"assign": [m, c], "track": p}
                 {"select": name}  {"save": true}  {"save_as": name}  {"delete": name}  {"rescan": true}
                 {"add": path}  {"remove": i}  {"move": [i, -1 | 1]}
```

`m` is the PL400 (0 … 7), `c` is the cart (0 … 3). Each POST answers with the new state.

The registry parameters (IS-07, IS-12, the API card, LOGIC): `carts/<n>/screw`, and for each cart
`carts/<n>/<c>/playing`, `play`, `loop`, `loop/toggle` and `track`.

## Files

| File | Job |
|---|---|
| `web/LIBRARY.ts` | The XTM face and its keys (`libraryHtml`, `paintLibrary`, `libraryClick`) |
| `web/library.css` | The look of the face |
| `rust/src/lib.rs` | The crate root: the shared state (playlists, carts, library), the constants and `flow_id` |
| `rust/src/store.rs` | The disk: the library folder and its scan, carts.json (load and save) |
| `rust/src/player.rs` | The audio: loads the tracks into the carts (decode threads, cache) and writes the eight PL400 flows |
| `rust/src/api.rs` | GET and POST /api/carts, and the devices list |
| `rust/src/decode.rs` | Decodes a file to 48 kHz stereo, and reads its length |
| `rust/src/plugin.rs` | Plugs the rack into the Tap: routes, devices, signal path, parameters |
| `rust/examples/use_it.rs` | A small program that uses the crate |
| `module.json` | The card of the module: its number, its engine and its guide |
| `rust/build.rs` | Writes the endpoint catalogue of the plugin |
| `test/module-test.json` | The view, the selectors, the crate and the API keys that `tools/module-test.mjs` checks |

The face uses the client of `/api/carts` (PL400.WBSps.ca `web/carts.ts`) through the shell
(`src/modules/carts-client.ts`), not from the PL400 repo.

The repo has two clones: the XTM mounts it as `Cart-Library.WBSps.ca/` (for `web/`), and the
[Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap) mounts it as
`modules/Cart-Library.WBSps.ca/` and builds `rust/` in its workspace (the `plugin/` contract of the Tap).

Test procedure and link check: [TEST.md](TEST.md).

## Licence

Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
