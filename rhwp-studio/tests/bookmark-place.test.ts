import test from 'node:test';
import assert from 'node:assert/strict';
import { bookmarkRange, selectedBlock } from '../src/core/bookmark-place.ts';
import type { BookmarkInfo, DocumentPosition } from '../src/core/types.ts';

const body = (paragraphIndex: number, charOffset: number): DocumentPosition => ({ sectionIndex: 0, paragraphIndex, charOffset });
const cell = (cellIndex: number, cellParaIndex: number, charOffset: number): DocumentPosition => ({
  sectionIndex: 0, paragraphIndex: cellParaIndex, charOffset, parentParaIndex: 7, controlIndex: 1, cellIndex, cellParaIndex,
  cellPath: [{ controlIndex: 1, cellIndex, cellParaIndex }],
});

test('a selection in one list of paragraphs gives a block', () => {
  assert.deepEqual(selectedBlock({ start: body(2, 3), end: body(4, 1) }), { place: { section: 0, para: 2, cellPath: [] }, start: 3, endPara: 4, end: 1 });
  assert.deepEqual(selectedBlock({ start: cell(5, 0, 2), end: cell(5, 1, 4) }), { place: { section: 0, para: 7, cellPath: [[1, 5, 0]] }, start: 2, endPara: 1, end: 4 });
});

test('no block for an empty selection and for text in different cells', () => {
  assert.equal(selectedBlock(null), null);
  assert.equal(selectedBlock({ start: body(2, 3), end: body(2, 3) }), null);
  assert.equal(selectedBlock({ start: cell(5, 0, 2), end: cell(6, 0, 4) }), null);
  assert.equal(selectedBlock({ start: body(2, 3), end: cell(5, 0, 1) }), null);
});

test('the caret goes to the block of a bookmark, also in a cell', () => {
  const mark = (changes: Partial<BookmarkInfo>): BookmarkInfo => ({
    name: 'x', sec: 0, para: 7, ctrlIdx: 0, charPos: 0, kind: 'block', place: { section: 0, para: 7, cellPath: [[1, 5, 0]] }, areas: ['table'], start: 2, endPara: 1, end: 4, ...changes,
  });
  const range = bookmarkRange(mark({}))!;
  assert.deepEqual([range.start.paragraphIndex, range.start.charOffset, range.end.paragraphIndex, range.end.charOffset], [0, 2, 1, 4]);
  assert.deepEqual(range.end.cellPath, [{ controlIndex: 1, cellIndex: 5, cellParaIndex: 1 }]);
  assert.deepEqual(selectedBlock(range), { place: mark({}).place, start: 2, endPara: 1, end: 4 }, 'both functions agree');
  const point = bookmarkRange(mark({ kind: 'point', place: { section: 0, para: 3, cellPath: [] }, areas: [], start: 9 }))!;
  assert.deepEqual([point.start, point.end], [body(3, 9), body(3, 9)]);
  assert.equal(bookmarkRange(mark({ areas: ['footnote'] })), null, 'a note has its own places');
});
