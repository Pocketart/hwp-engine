import test from 'node:test';
import assert from 'node:assert/strict';
import { memoBorder, MEMO_LINE_WIDTHS } from '../src/core/memo-shape.ts';

test('the border of a comment shows the line of the document', () => {
  assert.equal(MEMO_LINE_WIDTHS.length, 15);
  assert.deepEqual(memoBorder({ lineType: 0, lineWidth: 5 }), { style: 'none', width: 0 });
  assert.deepEqual(memoBorder({ lineType: 1, lineWidth: 1 }), { style: 'solid', width: 1 });
  assert.deepEqual(memoBorder({ lineType: 2, lineWidth: 9 }), { style: 'dashed', width: 4 });
  assert.deepEqual(memoBorder({ lineType: 8, lineWidth: 0 }), { style: 'double', width: 3 });
  assert.equal(memoBorder({ lineType: 1, lineWidth: 14 }).width, 6);
});
