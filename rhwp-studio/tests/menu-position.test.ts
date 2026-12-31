import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { readingKey } from '../src/ui/direction.ts';
import { menuPlace } from '../src/ui/menu-position.ts';

const view = { width: 1000, height: 700 };
const box = (left: number, top: number, width: number, height: number) => ({ left, top, right: left + width, bottom: top + height });

test('a menu opens below its title and gets no higher than the window', () => {
  const place = menuPlace(box(100, 40, 40, 26), { width: 240, height: 900 }, view, 'below');
  assert.deepEqual(place, { left: 100, top: 70, maxHeight: 622 });
});

test('a menu at the right edge moves to the left until it is in the window', () => {
  assert.equal(menuPlace(box(900, 40, 40, 26), { width: 240, height: 300 }, view, 'below').left, 752);
});

test('a submenu opens at the right, and at the left if it does not fit at the right', () => {
  assert.equal(menuPlace(box(100, 200, 240, 30), { width: 190, height: 100 }, view, 'beside').left, 336);
  assert.equal(menuPlace(box(740, 200, 240, 30), { width: 190, height: 100 }, view, 'beside').left, 554);
});

test('a submenu near the bottom moves up, and lies over its menu in a very narrow window', () => {
  assert.equal(menuPlace(box(100, 660, 240, 30), { width: 190, height: 300 }, view, 'beside').top, 392);
  const place = menuPlace(box(8, 100, 240, 30), { width: 190, height: 100 }, { width: 320, height: 568 }, 'beside');
  assert.ok(place.left >= 8 && place.left + 190 <= 312, `left ${place.left}`);
});

test('from right to left, a menu and a submenu open at the other side', () => {
  assert.equal(menuPlace(box(900, 40, 40, 26), { width: 240, height: 300 }, view, 'below', true).left, 700);
  assert.equal(menuPlace(box(20, 40, 40, 26), { width: 240, height: 300 }, view, 'below', true).left, 8);
  assert.equal(menuPlace(box(700, 200, 240, 30), { width: 190, height: 100 }, view, 'beside', true).left, 514);
  assert.equal(menuPlace(box(20, 200, 240, 30), { width: 190, height: 100 }, view, 'beside', true).left, 256);
  // As the box of an element, this one has no fields of its own.
  const element = Object.create(box(900, 40, 40, 26)) as ReturnType<typeof box>;
  assert.deepEqual(menuPlace(element, { width: 240, height: 900 }, view, 'below', true), { left: 700, top: 70, maxHeight: 622 });
});

test('from right to left, the left arrow key goes to the next control', () => {
  assert.equal(readingKey('ArrowLeft', true), 'ArrowRight');
  assert.equal(readingKey('ArrowRight', true), 'ArrowLeft');
  assert.equal(readingKey('ArrowDown', true), 'ArrowDown');
  assert.equal(readingKey('ArrowLeft', false), 'ArrowLeft');
});

test('the styles of the interface have no fixed side, because Arabic and Urdu go from right to left', () => {
  const directory = join(import.meta.dirname, '..', 'src', 'styles');
  for (const name of ['app-bar', 'menu-bar', 'toolbar', 'style-bar', 'outline-panel', 'status-bar', 'theme-switch', 'dialogs']) {
    const sides = readFileSync(join(directory, `${name}.css`), 'utf8')
      .match(/\b(?:margin|padding|border)-(?:left|right)\s*:|text-align:\s*(?:left|right)\b/g) ?? [];
    assert.deepEqual(sides, [], `${name}.css: use margin-inline-start and text-align: start`);
  }
});
