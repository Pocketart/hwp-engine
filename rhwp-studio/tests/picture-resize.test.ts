import test from 'node:test';
import assert from 'node:assert/strict';

import {
  arrowResizeDelta,
  boxAround,
  computeArrowResize,
  dragKeepsRatio,
  MIN_SIZE_HWP,
  resizedBox,
  resizedMemberProps,
  resizedPictureSize,
  resizedTurnedPicture,
  resizeRecord,
  smallestRatioScale,
  unrotatedBox,
  type ArrowKey,
} from '../src/engine/picture-resize.ts';

// 격자 1mm 기준 step (이동과 동일: mm → HWPUNIT)
const STEP = Math.round(1 * 7200 / 25.4); // 283

test('arrowResizeDelta는 →/←를 가로 증감, ↓/↑를 세로 증감으로 매핑한다', () => {
  assert.deepEqual(arrowResizeDelta('ArrowRight', STEP), { deltaW: STEP, deltaH: 0 });
  assert.deepEqual(arrowResizeDelta('ArrowLeft', STEP), { deltaW: -STEP, deltaH: 0 });
  assert.deepEqual(arrowResizeDelta('ArrowDown', STEP), { deltaW: 0, deltaH: STEP });
  assert.deepEqual(arrowResizeDelta('ArrowUp', STEP), { deltaW: 0, deltaH: -STEP });
});

test('computeArrowResize는 한 축만 step 만큼 변경한 before/after를 돌려준다', () => {
  const r = computeArrowResize('ArrowRight', 5776, 6592, STEP);
  assert.ok(r);
  assert.deepEqual(r.before, { width: 5776, height: 6592 });
  assert.deepEqual(r.after, { width: 5776 + STEP, height: 6592 });

  const r2 = computeArrowResize('ArrowUp', 5776, 6592, STEP);
  assert.ok(r2);
  assert.deepEqual(r2.after, { width: 5776, height: 6592 - STEP });
});

test('computeArrowResize는 최소 크기(MIN_SIZE_HWP) 아래로 줄이지 않는다', () => {
  // 최소 크기 직전: 클램프되어 MIN_SIZE_HWP에 멈춘다
  const r = computeArrowResize('ArrowLeft', MIN_SIZE_HWP + 10, 1000, STEP);
  assert.ok(r);
  assert.equal(r.after.width, MIN_SIZE_HWP);
  assert.equal(r.after.height, 1000);

  // 이미 최소 크기: 변화 없음 → null (불필요한 Undo 기록 방지)
  assert.equal(computeArrowResize('ArrowLeft', MIN_SIZE_HWP, 1000, STEP), null);
  assert.equal(computeArrowResize('ArrowUp', 1000, MIN_SIZE_HWP, STEP), null);
});

test('computeArrowResize는 비정상 입력에 null을 돌려준다', () => {
  assert.equal(computeArrowResize('ArrowRight', Number.NaN, 1000, STEP), null);
  assert.equal(computeArrowResize('ArrowRight', 1000, Number.POSITIVE_INFINITY, STEP), null);
  assert.equal(computeArrowResize('ArrowRight', 1000, 1000, 0), null);
  assert.equal(computeArrowResize('ArrowRight', 1000, 1000, -5), null);
  // 런타임 비검증 key — arrowResizeDelta 안전망이 무변화로 흡수해 null
  assert.equal(computeArrowResize('PageUp' as ArrowKey, 1000, 1000, STEP), null);
});

test('computeArrowResize는 비변경 축의 비정수 값을 보정하지 않는다', () => {
  // 가로만 변경: 세로의 소수값은 그대로 (의도치 않은 라운딩/Undo 기록 방지)
  const r = computeArrowResize('ArrowRight', 1000, 1234.5, STEP);
  assert.ok(r);
  assert.equal(r.after.width, 1000 + STEP);
  assert.equal(r.after.height, 1234.5);

  // 세로만 변경: 가로의 소수값은 그대로
  const r2 = computeArrowResize('ArrowDown', 999.25, 1000, STEP);
  assert.ok(r2);
  assert.equal(r2.after.width, 999.25);
  assert.equal(r2.after.height, 1000 + STEP);
});

test('확대는 모든 방향에서 격자 step 정수 단위로 일관된다', () => {
  const keys: ArrowKey[] = ['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight'];
  for (const key of keys) {
    const r = computeArrowResize(key, 10000, 10000, STEP);
    assert.ok(r, `${key} 변화 없음`);
    const dw = Math.abs(r.after.width - 10000);
    const dh = Math.abs(r.after.height - 10000);
    assert.deepEqual([dw, dh].sort((a, b) => a - b), [0, STEP], `${key} 증감 폭`);
  }
});

// A picture of 200 x 100 page pixels at (10, 20).
const BOX = { x: 10, y: 20, w: 200, h: 100 };
const STORED = { width: 15000, height: 7500 };
const near = (actual: number, expected: number, what: string) =>
  assert.ok(Math.abs(actual - expected) < 1e-9, `${what}: ${actual} is not ${expected}`);
const right = (b: { x: number; width: number }) => b.x + b.width;
const bottom = (b: { y: number; height: number }) => b.y + b.height;

test('a corner keeps the ratio of a picture, and Shift makes it free', () => {
  for (const corner of ['nw', 'ne', 'sw', 'se']) {
    assert.equal(dragKeepsRatio(corner, ['image'], false), true);
    assert.equal(dragKeepsRatio(corner, ['image'], true), false);
    assert.equal(dragKeepsRatio(corner, ['shape', 'image'], false), true, 'a picture in the selection');
    for (const type of ['shape', 'group', 'ole', 'line']) {
      assert.equal(dragKeepsRatio(corner, [type], false), false, `${type} has no ratio of its own`);
    }
  }
  for (const side of ['n', 'e', 's', 'w']) assert.equal(dragKeepsRatio(side, ['image'], false), false);
});

test('each corner keeps the ratio and leaves the opposite corner in its place', () => {
  // The pointer moves in one direction only. A free resize then changes only one side.
  for (const [corner, dx, dy] of [['se', 40, 0], ['nw', 40, 0], ['ne', 0, 30], ['sw', 0, -30]] as const) {
    const b = resizedBox(BOX, corner, dx, dy, 0, 0);
    near(b.width / b.height, 2, `${corner} ratio`);
    if (corner.includes('w')) near(right(b), 210, `${corner} right side`);
    else near(b.x, 10, `${corner} left side`);
    if (corner.includes('n')) near(bottom(b), 120, `${corner} lower side`);
    else near(b.y, 20, `${corner} upper side`);
  }
  // 40 px to the right is 32 px of width on the diagonal of a 2:1 picture.
  near(resizedBox(BOX, 'se', 40, 0, 0, 0).width, 232, 'width');
});

test('a free corner follows the pointer in both directions, also past the opposite side', () => {
  assert.deepEqual(resizedBox(BOX, 'se', 40, -30), { x: 10, y: 20, width: 240, height: 70 });
  assert.deepEqual(resizedBox(BOX, 'nw', 40, -30), { x: 50, y: -10, width: 160, height: 130 });
  assert.deepEqual(resizedBox(BOX, 'se', -250, 0), { x: -40, y: 20, width: 50, height: 100 });
});

test('a handle in the middle of a side changes one direction only', () => {
  assert.deepEqual(resizedBox(BOX, 'e', 30, 77), { x: 10, y: 20, width: 230, height: 100 });
  assert.deepEqual(resizedBox(BOX, 'n', 77, 30), { x: 10, y: 50, width: 200, height: 70 });
  // The stored height does not go through the rounded box of the page.
  const stored = { width: 15001, height: 7533 };
  const box = { ...BOX, h: 100.4 };
  assert.equal(resizedPictureSize(stored, box, resizedBox(box, 'e', 30, 0), 75).height, 7533);
});

test('a corner with a ratio stops at the smallest size and does not turn the picture over', () => {
  const smallest = smallestRatioScale([STORED]);
  const b = resizedBox(BOX, 'se', -900, -900, 0, smallest);
  near(b.x, 10, 'left side');
  near(b.y, 20, 'upper side');
  assert.deepEqual(resizedPictureSize(STORED, BOX, b, 75), { width: 2 * MIN_SIZE_HWP, height: MIN_SIZE_HWP });
  // A picture that is smaller than the limit can become larger, but not smaller.
  assert.equal(smallestRatioScale([{ width: 100, height: 100 }]), 1);
  // In a selection, the smallest object sets the limit.
  assert.equal(smallestRatioScale([STORED, { width: 566, height: 900 }]), 0.5);
});

test('the ratio of the stored size does not drift, and a squeezed picture starts at its shown size', () => {
  // A crop gives sizes that are not a number of pixels.
  const stored = { width: 12347, height: 4513 };
  const box = { x: 0, y: 0, w: 164.6, h: 60.2 };
  for (let dx = -100; dx <= 400; dx += 25) {
    const size = resizedPictureSize(stored, box, resizedBox(box, 'se', dx, 0, 0, 0), 75);
    const scale = size.width / stored.width;
    assert.ok(Math.abs(size.height - stored.height * scale) <= 1, `${dx}: ${JSON.stringify(size)}`);
  }
  // The table cell is narrow and shows a half of the stored size.
  const shown = { x: 0, y: 0, w: 100, h: 50 };
  assert.deepEqual(resizedPictureSize(STORED, shown, resizedBox(shown, 'e', 10, 0), 75), { width: 8250, height: 3750 });
});

test('a rotated picture keeps its ratio and the opposite corner stays on the page', () => {
  const angle = 30;
  const corner = (b: { x: number; y: number; width: number; height: number }) => {
    const rad = angle * Math.PI / 180;
    const [cx, cy] = [b.x + b.width / 2, b.y + b.height / 2];
    const [lx, ly] = [-b.width / 2, -b.height / 2];
    return [cx + lx * Math.cos(rad) - ly * Math.sin(rad), cy + lx * Math.sin(rad) + ly * Math.cos(rad)];
  };
  const start = corner({ x: BOX.x, y: BOX.y, width: BOX.w, height: BOX.h });
  for (const ratio of [0, null]) {
    const b = resizedBox(BOX, 'se', 50, 10, angle, ratio);
    const end = corner(b);
    near(end[0], start[0], 'x of the opposite corner');
    near(end[1], start[1], 'y of the opposite corner');
    if (ratio !== null) near(b.width / b.height, 2, 'ratio');
  }
});

test('all objects of a selection move and grow with the box, each direction with its own scale', () => {
  const member = { origWidth: 3750, origHeight: 1500, origHorzOffset: 7000, origVertOffset: 9000, bboxX: 110, bboxY: 70 };
  const free = resizedMemberProps(member, BOX, resizedBox(BOX, 'se', 200, 50), 75);
  assert.deepEqual(free, { width: 7500, height: 2250, horzOffset: 7000 + 100 * 75, vertOffset: 9000 + 25 * 75 });
  const ratio = resizedMemberProps(member, BOX, resizedBox(BOX, 'se', 200, 100, 0, 0), 75);
  assert.deepEqual(ratio, { width: 7500, height: 3000, horzOffset: 7000 + 100 * 75, vertOffset: 9000 + 50 * 75 });
});

test('the undo step of a resize names the changed values only', () => {
  const stored = { width: 100, height: 200, horzOffset: 3, vertOffset: 4 };
  assert.deepEqual(resizeRecord(stored, { ...stored, width: 90, vertOffset: 14 }), {
    before: { width: 100, vertOffset: 4 }, after: { width: 90, vertOffset: 14 }, changed: true,
  });
  assert.equal(resizeRecord(stored, { ...stored }).changed, false);
});

test('the box of a turned picture is on the picture itself', () => {
  // A picture of 320 x 160 at 90 degrees: the page layout gives the box around it.
  assert.deepEqual(
    unrotatedBox({ x: 280, y: 160, w: 160, h: 320, unrotatedW: 320, unrotatedH: 160 }),
    { x: 200, y: 240, w: 320, h: 160 },
  );
  // An object without the two values has its own box in the page layout.
  assert.deepEqual(unrotatedBox({ x: 1, y: 2, w: 3, h: 4 }), { x: 1, y: 2, w: 3, h: 4 });
  const around = boxAround({ x: 200, y: 240, width: 320, height: 160 }, 90);
  for (const [key, value] of Object.entries({ x: 280, y: 160, width: 160, height: 320 })) {
    near(around[key as keyof typeof around], value, key);
  }
});

test('a turned picture gets the size of its preview, and the file gets the box around it', () => {
  const box = { x: 200, y: 240, w: 320, h: 160 };
  const stored = { horzOffset: 21000, vertOffset: 12000 };
  // The right side of a picture at 90 degrees looks down. A drag of 40 pixels down makes it wider.
  const resized = resizedBox(box, 'e', 0, 40, 90);
  assert.deepEqual(resizedTurnedPicture(stored, box, resized, 90, 75), {
    unrotatedWidth: 27000, unrotatedHeight: 12000, width: 12000, height: 27000, horzOffset: 21000, vertOffset: 12000,
  });
  // At 45 degrees the box around the picture cannot say which side changed. The undo step still knows it.
  const wide = resizedTurnedPicture(stored, box, { x: 195, y: 245, width: 330, height: 150 }, 45, 75);
  const before = resizedTurnedPicture(stored, box, { x: 200, y: 240, width: 320, height: 160 }, 45, 75);
  assert.equal(wide.width, before.width);
  assert.equal(resizeRecord(before, wide).changed, true);
  assert.equal(resizeRecord(before, before).changed, false);
});

test('a picture that the page shows larger than its stored size keeps its stored ratio', () => {
  // The page rounds the box up. The new size starts from the values of the file.
  const box = { x: 0, y: 0, w: 100.4, h: 50.4 };
  const stored = { width: 7500, height: 3750 };
  assert.deepEqual(resizedPictureSize(stored, box, { x: 0, y: 0, width: 200.8, height: 100.8 }, 75), { width: 15000, height: 7500 });
  // A cell that is too narrow shows the picture smaller. Then the box on the page is the start.
  const narrow = { x: 0, y: 0, w: 50, h: 25 };
  assert.deepEqual(resizedPictureSize(stored, narrow, { x: 0, y: 0, width: 60, height: 30 }, 75), { width: 4500, height: 2250 });
});
