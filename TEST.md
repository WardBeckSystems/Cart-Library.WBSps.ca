# Test: Cart LIBRARY

The cart library manager: the playlists the PL400s play.

## Automated

From the XTM ([XTM.WBSps.ca](https://github.com/WardBeckSystems/XTM.WBSps.ca), where this repo is a submodule):

```sh
node tools/module-test.mjs Cart-Library.WBSps.ca
```

It runs what [test/module-test.json](test/module-test.json) lists:

- links: every link in this repo's Markdown and HTML resolves, files tracked by git, `#anchors` on their headings
- rust: `cargo test` of `wbs-carts` in the Audio Tap's checkout
- browser: the XTM built and opened headless, TONES → CARTS pressed: `.cl-mod`, `.cl-list`, `.cl-pl`; no part spilling out of a module, no script error
- api (when the Tap answers on :8467, GET only): `/api/carts` answers 200 JSON with the listed keys

Exit 0: every part passed or was skipped. A failure says why under the summary table; the screenshot is in the scratch folder.

## By hand

Start the Audio Tap (`http://localhost:8467`) and open the XTM.

1. Put a few audio files in `~/Music/Carts` (or `WBS_CARTS_DIR`) and open TONES → CARTS.
2. LIBRARY: RESCAN lists them; pick one and ADD: it goes to the end of the playlist (TRACKS).
3. TRACKS: pick a track, UP / DOWN move it, REMOVE takes it out; PL400 #1 plays 1-4, #2 5-8.
4. SAVE lights while there are changes; press it: it goes out. SAVE AS names a copy; DELETE pressed twice removes the playlist.
5. BACK / NEXT step round the playlists; the PL400s follow.

## Links

[.github/workflows/links.yml](.github/workflows/links.yml) checks every Markdown link on each push, pull request and weekly
(two at a time; a 429 counts as fine). Outside links from here: add `--external` to the command above.
