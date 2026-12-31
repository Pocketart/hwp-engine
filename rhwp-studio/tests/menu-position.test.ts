import test from 'node:test';
import assert from 'node:assert/strict';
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
