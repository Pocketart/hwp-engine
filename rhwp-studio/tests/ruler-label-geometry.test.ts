import test from 'node:test';
import assert from 'node:assert/strict';

import { isRulerLabelInsidePage, isRulerTickFree } from '../src/view/ruler-label-geometry.ts';

const PX_PER_MM = 96 / 25.4;

test('A4 155%에서 20cm 라벨은 보이고 21cm 끝 라벨은 숨긴다', () => {
  const zoom = 1.55;
  const pageLeft = 248;
  const pageWidth = 210 * PX_PER_MM * zoom;
  const labelWidth = 11;

  assert.equal(
    isRulerLabelInsidePage(pageLeft + 200 * PX_PER_MM * zoom, labelWidth, pageLeft, pageWidth),
    true,
  );
  assert.equal(
    isRulerLabelInsidePage(pageLeft + 210 * PX_PER_MM * zoom, labelWidth, pageLeft, pageWidth),
    false,
  );
});

test('끝 tick 안쪽이라도 라벨 폭이 용지 경계를 넘으면 숨긴다', () => {
  assert.equal(isRulerLabelInsidePage(98, 6, 0, 100), false);
  assert.equal(isRulerLabelInsidePage(97, 6, 0, 100), true);
});

test('잘못된 좌표나 음수 크기는 표시하지 않는다', () => {
  assert.equal(isRulerLabelInsidePage(Number.NaN, 6, 0, 100), false);
  assert.equal(isRulerLabelInsidePage(50, -1, 0, 100), false);
  assert.equal(isRulerLabelInsidePage(50, 6, 0, -1), false);
});

test('a small line of the ruler never touches a number', () => {
  const mmPx = 96 / 25.4;
  assert.equal(isRulerTickFree(1, 10, mmPx), true, 'no number stands at 0');
  assert.equal(isRulerTickFree(9, 10, mmPx), false);
  assert.equal(isRulerTickFree(11, 10, mmPx), false);
  assert.equal(isRulerTickFree(8, 10, mmPx), true);
  assert.equal(isRulerTickFree(98, 10, mmPx), true, 'two digits also leave the second line');
  assert.equal(isRulerTickFree(99, 10, mmPx), false);
  assert.equal(isRulerTickFree(99, 10, mmPx * 3), true, 'a large zoom has room for each line');
});
