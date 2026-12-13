/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The face of the cart LIBRARY manager: the first module of the CARTS rack, two modules wide (user, 2026-12-06: "I
 * would like a library module manager", "this handles the save and the playlists all in the dot matrix style"). It
 * shows no model number, because no model number is known.
 *
 *   PLAYLIST   The playlist that the PL400s play, on a red screen. A click shows the list of playlists. BACK / NEXT
 *              step through them. SAVE keeps each playlist in the TAP (on while some changes are not kept). SAVE AS
 *              names a copy on the dot keyboard and plays it. DELETE, pushed two times, removes the playlist.
 *   LIBRARY    The files in the library folder (~/Music/Carts on the computer of the TAP), one red line each. The
 *              picked file is green. ◀ ▶ change the page. ADD puts the picked file at the end of the playlist. RESCAN
 *              reads the folder again.
 *   TRACKS     The playlist in order, with its place before each name (PL400 #1 plays 1-4, #2 plays 5-8 …). ◀ ▶
 *              change the page. UP / DOWN move the picked track. REMOVE takes it out.
 *
 * Why a separate file: the face is one module. Used by: src/views/carts-view.ts.
 */

import { carts, nameOf, clock } from '../../src/modules/carts-client';
import { dotNameSvg, fitDots, setDotName } from '../../src/views/xtm/lib/dot-name';
import { openDotMenu, dotMenuOpenFrom, closeDotMenu } from '../../src/views/xtm/lib/dot-select';
import { openDotKeyboard } from '../../src/views/xtm/lib/dot-keyboard';

/** Escapes text for HTML. */
const esc = (v: unknown) => String(v ?? '').replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]!));
/** The characters in each line, and the lines on each page. Why: the red lists have a fixed size. */
const COLS = 16;
const LINES = 7;

/** The picks and the pages of this browser, and the time of the first DELETE push. Why: the TAP does not keep them. */
const ui = { libPage: 0, plPage: 0, libPick: '', plPick: -1, deleteArmed: 0 };

/** Draws one red line of a list, green when picked (css .wbs-sels-dm). It has a fixed width; a longer name is cut to fit. Why: all the lists use it. */
function line(text: string, attrs: string, on: boolean, title: string): string {
  const t = fitDots(text.toUpperCase(), COLS);
  return `<button type="button" class="wbs-sel${on ? ' active' : ''}" aria-pressed="${on}" ${attrs} title="${esc(title)}"><span class="dm-name" style="--dm-cols:${COLS}"><span class="dm-sr">${esc(text)}</span>`
    + dotNameSvg(t, COLS, 'red').replace('<svg ', '<svg class="dm-r" ') + dotNameSvg(t, COLS, 'green').replace('<svg ', '<svg class="dm-g" ') + '</span></button>';
}
/** An empty line. Why: each list shows LINES lines, also when it has fewer items. */
const blankLine = '<div class="wbs-sel cl-blank" aria-hidden="true"></div>';

/** Gives the number of pages for `n` lines (min. 1). */
const pages = (n: number) => Math.max(1, Math.ceil(n / LINES));
/** Draws one key; it is disabled without the TAP. Why: all the groups use it. */
const key = (label: string, attrs: string, title: string, on = false, enabled = true) =>
  `<button type="button" class="wbs-key${on ? ' active' : ''}" aria-pressed="${on}" ${attrs} title="${esc(title)}"${enabled && carts.online ? '' : ' disabled'}>${label}</button>`;

/** Draws the LIBRARY group: one page of files and its keys. */
function libraryGrp(): string {
  const lib = carts.s.library;
  ui.libPage = Math.min(ui.libPage, pages(lib.length) - 1);
  const shown = lib.slice(ui.libPage * LINES, ui.libPage * LINES + LINES);
  const lines = shown.map((t) => line(t.name, `data-cl-lib="${esc(t.path)}"`, t.path === ui.libPick, `${t.path} · ${clock(t.secs)}`));
  if (!lib.length) lines.push(line(carts.online ? 'NO FILES' : 'NO TAP', 'data-cl-none disabled', false, carts.online ? `Put audio files in ${carts.s.dir}, then RESCAN` : 'Start the Ward-Beck Audio Tap: it holds the library'));
  while (lines.length < LINES) lines.push(blankLine);
  return `<div class="wbs-mod-grp cl-list" data-title="LIBRARY ${ui.libPage + 1}/${pages(lib.length)}" title="${esc(carts.s.dir)}">
      <div class="wbs-sels wbs-sels-dm" role="listbox" aria-label="Library">${lines.join('')}</div>
      <div class="wbs-keys" style="--wbs-keys:4">${key('◀', 'data-cl-page="lib:-1"', 'The page before')}${key('▶', 'data-cl-page="lib:1"', 'The next page')}${key('ADD', 'data-cl-add', 'ADD the picked file at the end of the playlist', false, !!ui.libPick)}${key('RESCAN', 'data-cl-rescan', `Read the library folder again (${carts.s.dir})`)}</div>
    </div>`;
}

/** Draws the TRACKS group: one page of the playlist and its keys. */
function tracksGrp(): string {
  const tr = carts.s.tracks;
  ui.plPage = Math.min(ui.plPage, pages(tr.length) - 1);
  if (ui.plPick >= tr.length) ui.plPick = -1;
  const from = ui.plPage * LINES;
  const lines = tr.slice(from, from + LINES).map((p, k) => {
    const i = from + k;
    return line(`${String(i + 1).padStart(2, '0')} ${p ? nameOf(carts.s, p) : '-'}`, `data-cl-track="${i}"`, i === ui.plPick, p ? `${i + 1}: ${p}` : `${i + 1}: empty`);
  });
  while (lines.length < LINES) lines.push(blankLine);
  const picked = ui.plPick >= 0;
  return `<div class="wbs-mod-grp cl-list" data-title="TRACKS ${ui.plPage + 1}/${pages(tr.length)}">
      <div class="wbs-sels wbs-sels-dm" role="listbox" aria-label="The playlist's tracks">${lines.join('')}</div>
      <div class="wbs-keys" style="--wbs-keys:5">${key('◀', 'data-cl-page="pl:-1"', 'The page before')}${key('▶', 'data-cl-page="pl:1"', 'The next page')}${key('UP', 'data-cl-move="-1"', 'Move the picked track up', false, picked)}${key('DOWN', 'data-cl-move="1"', 'Move the picked track down', false, picked)}${key('REMOVE', 'data-cl-remove', 'Take the picked track out of the playlist', false, picked)}</div>
    </div>`;
}

/** Draws the PLAYLIST group: the screen and its keys. DELETE is armed for 3 s after the first push. */
function playlistGrp(): string {
  const s = carts.s, armed = Date.now() - ui.deleteArmed < 3000;
  return `<div class="wbs-mod-grp cl-pl" data-title="PLAYLIST">
      <span class="dm-name cl-pl-scr" role="button" tabindex="0" aria-haspopup="listbox" data-cl-pl-scr aria-label="${esc(`Playlist ${s.current}: the list`)}" title="${esc(`${s.current}: ${s.tracks.length} tracks${s.dirty ? ' · changes not saved' : ''}`)}"></span>
      <div class="wbs-keys" style="--wbs-keys:5">${key('BACK', 'data-cl-step="-1"', 'The playlist before', false, s.playlists.length > 1)}${key('NEXT', 'data-cl-step="1"', 'The next playlist', false, s.playlists.length > 1)}${key('SAVE', 'data-cl-save', s.dirty ? 'SAVE: keep the changes (lit: not kept yet)' : 'SAVE: every playlist kept', s.dirty)}${key('SAVE AS', 'data-cl-save-as', 'SAVE AS: a copy under a new name')}${key('DELETE', 'data-cl-delete', armed ? 'Press again to throw this playlist away' : 'DELETE: press twice', armed, s.playlists.length > 1)}</div>
    </div>`;
}

/** Draws the whole LIBRARY module. Why: the carts view puts it first in the rack. */
export function libraryHtml(): string {
  return `<section class="wbs-mod cl-mod" aria-label="Cart library" title="${esc(`The cart library: ${carts.s.dir || 'the TAP\'s ~/Music/Carts'}`)}">
    <div class="wbs-mod-top"><span>WBS</span><i class="wbs-screw"></i><span></span></div>
    ${playlistGrp()}${libraryGrp()}${tracksGrp()}
    <div class="wbs-mod-does">CART LIBRARY</div>
  </section>`;
}

/** Updates the playlist name on its screen: green while a cart plays, red when no cart plays. Why: the carts view calls it after each answer of the TAP. */
export function paintLibrary(root: ParentNode): void {
  const scr = root.querySelector<HTMLElement>('[data-cl-pl-scr]');
  if (!scr) return;
  const live = carts.s.modules.some((m) => m.carts.some((c) => c.playing));
  const text = carts.online ? carts.s.current : 'NO TAP';
  const look = `${text}|${live}`;
  if (scr.dataset.dm !== look) { scr.dataset.dm = look; setDotName(scr, text, COLS, live ? 'green' : 'red'); }
}

/** Handles a click in the LIBRARY. Gives true when the click was for the LIBRARY (it calls `redraw` when needed). Why: the carts view sends each click here first. */
export function libraryClick(e: Event, redraw: () => void): boolean {
  const t = e.target as HTMLElement;
  const s = carts.s;
  const scr = t.closest<HTMLElement>('[data-cl-pl-scr]');
  if (scr) {
    e.preventDefault();
    if (dotMenuOpenFrom(scr)) { closeDotMenu(); return true; }
    openDotMenu(scr, s.playlists.map((p) => ({ value: p, label: p })), s.current, (v) => { if (v !== s.current) void carts.send({ select: v }); }, scr, 'Playlist');
    return true;
  }
  const b = t.closest<HTMLButtonElement>('button');
  if (!b || b.disabled || !b.closest('.cl-mod')) return false;
  if (b.dataset.clLib !== undefined) { ui.libPick = ui.libPick === b.dataset.clLib ? '' : b.dataset.clLib; redraw(); return true; }
  if (b.dataset.clTrack !== undefined) { const i = +b.dataset.clTrack; ui.plPick = ui.plPick === i ? -1 : i; redraw(); return true; }
  if (b.dataset.clPage) {
    const [which, d] = b.dataset.clPage.split(':') as ['lib' | 'pl', string];
    const n = pages(which === 'lib' ? s.library.length : s.tracks.length);
    const k = which === 'lib' ? 'libPage' : 'plPage';
    ui[k] = (ui[k] + +d + n) % n;
    redraw();
    return true;
  }
  if (b.dataset.clAdd !== undefined && ui.libPick) {
    void carts.send({ add: ui.libPick }).then(() => { ui.plPage = pages(carts.s.tracks.length) - 1; ui.plPick = carts.s.tracks.length - 1; redraw(); });
    return true;
  }
  if (b.dataset.clRescan !== undefined) { void carts.send({ rescan: true }); return true; }
  if (b.dataset.clMove && ui.plPick >= 0) {
    const d = +b.dataset.clMove, to = ui.plPick + d;
    if (to < 0 || to >= s.tracks.length) return true;
    void carts.send({ move: [ui.plPick, d] }).then(() => { ui.plPick = to; ui.plPage = Math.floor(to / LINES); redraw(); });
    return true;
  }
  if (b.dataset.clRemove !== undefined && ui.plPick >= 0) { void carts.send({ remove: ui.plPick }); ui.plPick = -1; return true; }
  if (b.dataset.clStep) {
    const i = s.playlists.indexOf(s.current), n = s.playlists.length;
    void carts.send({ select: s.playlists[(i + +b.dataset.clStep + n) % n] });
    return true;
  }
  if (b.dataset.clSave !== undefined) { void carts.send({ save: true }); return true; }
  if (b.dataset.clSaveAs !== undefined) {
    openDotKeyboard({ title: 'PLAYLIST', value: s.current, max: COLS, words: s.playlists, done: (v) => { if (v) void carts.send({ save_as: v }); } });
    return true;
  }
  if (b.dataset.clDelete !== undefined) {
    if (Date.now() - ui.deleteArmed < 3000) { ui.deleteArmed = 0; void carts.send({ delete: s.current }); }
    else { ui.deleteArmed = Date.now(); redraw(); setTimeout(redraw, 3100); }
    return true;
  }
  return false;
}
