/**
 * The toolbar: what it has, in which order, and which tools go into the panel "More tools" of a small window.
 *
 * e2e/toolbar.test.mjs measures the real toolbar in many windows.
 */
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { fittingGroups } from '../src/ui/toolbar-fit.ts';
import { INDENT_STEP_PT, nextIndentPt } from '../src/command/letter-format.ts';

const read = (path: string) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');
const html = read('index.html');
const start = html.indexOf('<div id="toolbar"');
const toolbar = html.slice(start, html.indexOf('id="file-input"'));
const context = toolbar.indexOf('<div id="context-tools"');
const more = toolbar.indexOf('<div id="tb-more"');
const row = toolbar.slice(0, context);
const button = (id: string) => toolbar.match(new RegExp(`<button[^>]*id="${id}"[\\s\\S]*?</button>`))?.[0] ?? assert.fail(`no #${id}`);

test('all groups stay while there is room', () => {
  assert.deepEqual(fittingGroups([{ width: 50 }, { width: 50 }], 100, false), [true, true]);
  assert.deepEqual(fittingGroups([], 0, false), []);
});

test('the groups at the right go first, and nothing at the left moves', () => {
  const groups = [{ width: 100 }, { width: 200, first: true }, { width: 50 }, { width: 80 }];
  assert.deepEqual(fittingGroups(groups, 400, false), [true, true, true, false]);
  assert.deepEqual(fittingGroups(groups, 349, false), [true, true, false, false]);
  assert.deepEqual(fittingGroups(groups, 40, false), [false, false, false, false]);
  for (let room = 0; room < 500; room++) {
    const stays = fittingGroups(groups, room, false);
    assert.equal(stays.lastIndexOf(true), stays.filter(Boolean).length - 1, `no hole in the row at ${room} px`);
  }
});

test('in a small window, the groups that give way go before bold and the colors', () => {
  const groups = [{ width: 100 }, { width: 200, first: true }, { width: 50 }, { width: 80 }];
  assert.deepEqual(fittingGroups(groups, 400, true), [true, false, true, true]);
  assert.deepEqual(fittingGroups(groups, 200, true), [true, false, true, false]);
});

test('the left margin goes from step to step, and never below zero', () => {
  assert.equal(nextIndentPt(0, 1), INDENT_STEP_PT);
  assert.equal(nextIndentPt(INDENT_STEP_PT, 1), 2 * INDENT_STEP_PT);
  assert.equal(nextIndentPt(7, 1), INDENT_STEP_PT);
  assert.equal(nextIndentPt(27, -1), INDENT_STEP_PT);
  assert.equal(nextIndentPt(INDENT_STEP_PT + 0.02, -1), 0, 'the rounding of the engine is not a step');
  assert.equal(nextIndentPt(INDENT_STEP_PT - 0.02, 1), 2 * INDENT_STEP_PT);
  assert.equal(nextIndentPt(0, -1), 0);
  assert.equal(nextIndentPt(-10, -1), 0);
});

test('the tools have one order, from the search to clear format', () => {
  const order = [
    'id="tb-search"', 'data-cmd="edit:undo"', 'data-cmd="edit:redo"', 'data-cmd="file:print"', 'data-cmd="edit:format-copy"',
    'id="btn-tb-zoom"', 'id="style-name"', 'id="font-lang"', 'id="font-name"', 'id="btn-size-down"', 'id="font-size"',
    'id="btn-size-up"', 'id="btn-bold"', 'id="btn-italic"', 'id="btn-underline"', 'id="btn-text-color"', 'id="btn-highlight"',
    'data-cmd="insert:hyperlink"', 'data-cmd="insert:memo-here"', 'data-cmd="insert:image"', 'data-cmd="table:create"',
    'id="btn-align"', 'id="linespacing-select"', 'id="tb-numbering"', 'id="tb-bullet"', 'data-cmd="format:indent-decrease"',
    'data-cmd="format:indent-increase"', 'data-cmd="format:clear"',
  ];
  const places = order.map((tool) => row.indexOf(tool));
  assert.ok(places.every((place) => place >= 0), `missing: ${order.filter((_, index) => places[index] < 0)}`);
  assert.deepEqual(places, [...places].sort((left, right) => left - right));
  assert.ok(context > 0 && more > context, 'the tools of a context and the button "More tools" come last');
});

test('each tool is one element, in the row or in the panel', () => {
  const ids = Array.from(toolbar.matchAll(/ id="([^"]+)"/g), (match) => match[1]);
  assert.deepEqual(ids.filter((id, index) => ids.indexOf(id) !== index), []);
  const commands = Array.from((row + toolbar.slice(more)).matchAll(/data-cmd="([^"]+)"/g), (match) => match[1]);
  // The first entry in the menu of the paste button does the same as the button.
  assert.deepEqual(commands.filter((command, index) => commands.indexOf(command) !== index), ['edit:paste']);
  for (const side of ['left', 'center', 'right', 'justify', 'distribute', 'split']) {
    assert.ok(row.includes(`id="btn-align-${side}"`), `alignment ${side}`);
  }
});

test('the style list has the default style before a document is open', () => {
  assert.match(toolbar, /<select id="style-name"[^>]*>\s*<option value="0"[^>]*>바탕글<\/option>\s*<\/select>/);
});

test('only a button that opens a panel says so, and its panel exists', () => {
  const openers = Array.from(toolbar.matchAll(/<button[^>]*aria-haspopup[^>]*>/g), (match) => match[0]);
  assert.ok(openers.length >= 6);
  for (const opener of openers) {
    assert.match(opener, /aria-expanded="false"/);
    const panel = opener.match(/aria-controls="([^"]+)"/)?.[1];
    assert.match(toolbar, new RegExp(`id="${panel}" class="dd-panel`), `the panel of ${opener}`);
  }
  assert.doesNotMatch(button('btn-strike'), /aria-haspopup|tb-arrow/);
  for (const id of ['btn-align', 'tb-bullet', 'btn-tb-zoom']) assert.match(button(id), /tb-arrow/, id);
});

test('each tool has a name and an icon of the one set, in the color of the text', () => {
  const icons = read('src/styles/icons.css');
  assert.match(icons, /\.icon[^{]*\{[^}]*background:\s*currentColor/);
  for (const markup of toolbar.match(/<button[\s\S]*?<\/button>/g) ?? []) {
    const icon = markup.match(/class="icon (icon-[\w-]+)"/)?.[1];
    if (icon) assert.match(icons, new RegExp(`\\.${icon}\\s*[,{]`), icon);
    assert.ok(/ title="[^"]+"/.test(markup) || /class="dd-label"/.test(markup), `no name: ${markup.slice(0, 90)}`);
    assert.match(markup, /<button type="button"/);
  }
  assert.doesNotMatch(icons, /background-image/);
});
