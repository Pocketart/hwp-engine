/** A width that a person types for a cell changes the whole column, so that the lines of the table stay straight. */
import test from 'node:test';
import assert from 'node:assert/strict';

import { cellSizeUpdates, type CellBox } from '../src/core/cell-size.ts';

const cell = (row: number, col: number, width: number, height = 10, colSpan = 1, rowSpan = 1): CellBox => ({ row, col, rowSpan, colSpan, width, height });
/** Two rows of three columns. In a third row, one cell is as wide as the first two columns. */
const TABLE = [cell(0, 0, 100), cell(0, 1, 50), cell(0, 2, 30), cell(1, 0, 100), cell(1, 1, 50), cell(1, 2, 30), cell(2, 0, 150, 10, 2), cell(2, 2, 30)];
const after = (chosen: number[], size: { width?: number; height?: number }) => {
  const updates = cellSizeUpdates(TABLE, chosen, size);
  return TABLE.map((one, index) => {
    const update = updates.find((change) => change.cellIdx === index);
    return [one.width + (update?.widthDelta ?? 0), one.height + (update?.heightDelta ?? 0)];
  });
};

test('all cells of the column get the width, and a merged cell grows with its column', () => {
  assert.deepEqual(after([4], { width: 80 }).map(([width]) => width), [100, 80, 30, 100, 80, 30, 180, 30]);
});

test('a merged cell changes its last column', () => {
  assert.deepEqual(after([6], { width: 170 }).map(([width]) => width), [100, 70, 30, 100, 70, 30, 170, 30]);
});

test('several chosen columns get the same width', () => {
  assert.deepEqual(after([0, 1, 3, 4], { width: 60 }).map(([width]) => width), [60, 60, 30, 60, 60, 30, 120, 30]);
});

test('the whole row gets the height, and the same size changes nothing', () => {
  assert.deepEqual(after([4], { height: 25 }).map(([, height]) => height), [10, 10, 10, 25, 25, 25, 10, 10]);
  assert.deepEqual(cellSizeUpdates(TABLE, [4], { width: 50, height: 10 }), []);
});
