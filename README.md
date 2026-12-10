# Cart-Library.WBSps.ca

The cart **LIBRARY** manager of the Ward-Beck XTM: first in the CARTS rack (the footer's TONES drop-up), two modules
wide, every list and name on red dot matrix. It keeps the playlists the [PL400](https://github.com/WardBeckSystems/PL400.WBSps.ca)
cart players play.

| Group | What it does |
|---|---|
| PLAYLIST | The playlist on a red screen (a click: the list of playlists); BACK / NEXT step round them. **SAVE** keeps every playlist (lit while there are changes not kept). **SAVE AS** names a copy on the dot keyboard. **DELETE**, pressed twice, throws the playlist away. |
| LIBRARY | The files in the library folder, a red line each, the picked one green; ◀ ▶ page; **ADD** puts the picked file at the end of the playlist; **RESCAN** reads the folder again. |
| TRACKS | The playlist in order, its place before each name: PL400 #1 plays 1-4, #2 5-8 …; ◀ ▶ page; **UP** / **DOWN** move the picked track; **REMOVE** takes it out. |

| File | |
|---|---|
| `web/LIBRARY.ts` | the face and its keys (`libraryHtml`, `paintLibrary`, `libraryClick`) |
| `web/library.css` | its look |

The Audio Tap holds the library and the playlists (`rust/`, `/api/carts`): the folder `~/Music/Carts` (or
`WBS_CARTS_DIR`), the playlists in `carts.json` beside the Tap's log.

## Layout

The face and the engine go together, one repo:

| | |
|---|---|
| `web/` | the XTM face, mounted in [XTM.WBSps.ca](https://github.com/WardBeckSystems/XTM.WBSps.ca) as `Cart-Library.WBSps.ca/` |
| `rust/` | the [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap) plugin (crate `wbs-carts`, `/api/carts`), mounted in the Tap as `modules/Cart-Library.WBSps.ca/` and built in its workspace (it plugs into the Tap's `plugin/` contract) |

Test procedure and link check: [TEST.md](TEST.md).

Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
