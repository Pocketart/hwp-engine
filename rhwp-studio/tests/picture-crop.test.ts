import test from 'node:test';
import assert from 'node:assert/strict';

import {
  cropCuts, cropView, dragCropWindow, isCropped, type CropBox, type PictureCropValues,
} from '../src/engine/picture-crop.ts';

// A picture of 320 x 160 pixels. The page shows it in 200 x 100 pixels at (50, 30).
const FULL: PictureCropValues = {
  width: 24000, height: 12000, left: 0, top: 0, right: 0, bottom: 0,
  horzFlip: false, vertFlip: false, inset: [0, 0, 0, 0],
};
const FRAME: CropBox = { x: 50, y: 30, w: 200, h: 100 };
const boxes = (actual: CropBox, expected: CropBox, what = '') => {
  for (const key of ['x', 'y', 'w', 'h'] as const) {
    assert.ok(Math.abs(actual[key] - expected[key]) < 1e-9, `${what} ${key}: ${actual[key]}, expected ${expected[key]}`);
  }
};

test('a picture without a crop fills its frame', () => {
  const view = cropView(FULL, FRAME);
  boxes(view.full, FRAME);
  boxes(view.window, FRAME);
  assert.equal(isCropped(FULL), false);
});

test('each handle cuts its own sides, and the amounts are in the units of the file', () => {
  const view = cropView(FULL, FRAME);
  // 20 page pixels are 32 pixels of the picture, and 2400 units.
  const cases: [string, number, number, [number, number, number, number]][] = [
    ['w', 20, 99, [2400, 0, 0, 0]],
    ['n', 99, 10, [0, 1200, 0, 0]],
    ['e', -20, 99, [0, 0, 2400, 0]],
    ['s', 99, -10, [0, 0, 0, 1200]],
    ['nw', 20, 10, [2400, 1200, 0, 0]],
    ['se', -20, -10, [0, 0, 2400, 1200]],
    ['ne', -20, 10, [0, 1200, 2400, 0]],
    ['sw', 20, -10, [2400, 0, 0, 1200]],
  ];
  for (const [dir, dx, dy, [left, top, right, bottom]] of cases) {
    const window = dragCropWindow(view, dir, dx, dy);
    assert.deepEqual(cropCuts(FULL, view, window), { left, top, right, bottom }, dir);
  }
});

test('a crop opens again with the full picture around it, and becomes larger up to the full picture', () => {
  const crop = { ...FULL, left: 6000, top: 0, right: 3000, bottom: 6000 };
  assert.equal(isCropped(crop), true);
  const view = cropView(crop, { x: 100, y: 30, w: 125, h: 50 });
  boxes(view.full, FRAME, 'full picture');
  // A side that does not move keeps its exact amount.
  assert.deepEqual(cropCuts(crop, view, view.window), { left: 6000, top: 0, right: 3000, bottom: 6000 });
  const window = dragCropWindow(view, 'w', -500, 0);
  boxes(window, { x: 50, y: 30, w: 175, h: 50 }, 'the border of the picture stops the handle');
  assert.deepEqual(cropCuts(crop, view, window), { left: 0, top: 0, right: 3000, bottom: 6000 });
});

test('a handle stops before nothing is left', () => {
  const view = cropView(FULL, FRAME);
  for (const [dir, dx, dy] of [['w', 900, 0], ['e', -900, 0], ['n', 0, 900], ['s', 0, -900], ['nw', 900, 900], ['se', -900, -900]] as const) {
    const window = dragCropWindow(view, dir, dx, dy);
    assert.ok(window.w >= 3.7 && window.h >= 3.7, `${dir}: ${JSON.stringify(window)}`);
    const cuts = cropCuts(FULL, view, window);
    assert.ok(cuts.left + cuts.right < FULL.width && cuts.top + cuts.bottom < FULL.height, dir);
  }
});

test('a flipped picture cuts the side that the page shows there', () => {
  const crop = { ...FULL, left: 6000, right: 3000, horzFlip: true, vertFlip: true };
  const view = cropView(crop, { x: 75, y: 30, w: 125, h: 100 });
  // The page shows the right side of the picture, with its 3000 units, on the left.
  boxes(view.full, FRAME);
  const cuts = cropCuts(crop, view, dragCropWindow(view, 'nw', 10, 10));
  assert.deepEqual(cuts, { left: 6000, top: 0, right: 4200, bottom: 1200 });
});

test('the inner margin of the frame is not a part of the picture', () => {
  const crop = { ...FULL, inset: [0.1, 0.2, 0.1, 0] as [number, number, number, number] };
  boxes(cropView(crop, FRAME).full, { x: 70, y: 50, w: 160, h: 80 });
});

test('a visible part that is larger than the picture stays as it is until its side moves', () => {
  const crop = { ...FULL, left: -2400 };
  const view = cropView(crop, { x: 30, y: 30, w: 220, h: 100 });
  boxes(view.full, FRAME);
  assert.deepEqual(cropCuts(crop, view, dragCropWindow(view, 'e', -20, 0)), { left: -2400, top: 0, right: 2400, bottom: 0 });
  boxes(dragCropWindow(view, 'w', -50, 0), view.window);
});
