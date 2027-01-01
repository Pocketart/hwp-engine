/** The caret and a table of contents: is it in one, and where is it after an update. */
import test from 'node:test';
import assert from 'node:assert/strict';

import { afterUpdate, contentsAt, sumOfUpdates } from '../src/core/contents-place.ts';
import type { TableOfContentsResult } from '../src/core/contents.ts';
import type { DocumentPosition } from '../src/core/types.ts';

const body = (paragraphIndex: number, charOffset = 2): DocumentPosition => ({ sectionIndex: 0, paragraphIndex, charOffset });
const cell = (para: number, cellIndex: number, cellParaIndex: number): DocumentPosition => ({
  sectionIndex: 0, paragraphIndex: cellParaIndex, charOffset: 2, parentParaIndex: para, controlIndex: 0, cellIndex, cellParaIndex,
  cellPath: [{ controlIndex: 0, cellIndex, cellParaIndex }],
});
const inBody = { place: { section: 0, para: 3, cellPath: [] }, endPara: 7 };
const inCell = { place: { section: 0, para: 9, cellPath: [[0, 1, 2]] as [number, number, number][] }, endPara: 4 };

test('the table of contents with the caret', () => {
  const all = [inBody, inCell];
  assert.equal(contentsAt(all, body(3)), inBody);
  assert.equal(contentsAt(all, body(7)), inBody);
  assert.equal(contentsAt(all, body(2)), undefined);
  assert.equal(contentsAt(all, body(8)), undefined);
  assert.equal(contentsAt(all, { ...body(4), sectionIndex: 1 }), undefined);
  assert.equal(contentsAt(all, cell(9, 1, 4)), inCell);
  assert.equal(contentsAt(all, cell(9, 2, 4)), undefined, 'another cell');
  assert.equal(contentsAt(all, cell(5, 1, 3)), undefined, 'a table in the lines of the other one');
  const caption = { ...cell(9, 65534, 2), cellPath: [{ controlIndex: 0, cellIndex: 65534, cellParaIndex: 2 }] };
  assert.equal(contentsAt(all, caption), undefined, 'a caption has no table of contents');
});

test('the caret after an update stays in its text', () => {
  const [more, less] = [inBody.endPara + 2, inBody.endPara - 3];
  assert.deepEqual(afterUpdate(body(2), inBody, more), body(2));
  assert.deepEqual(afterUpdate(body(8), inBody, more), body(10));
  assert.deepEqual(afterUpdate(body(8), inBody, less), body(5));
  assert.deepEqual(afterUpdate(body(4), inBody, less), body(4));
  assert.deepEqual(afterUpdate(body(7), inBody, less), body(4, 0), 'its line is gone');
  assert.deepEqual(afterUpdate({ ...body(8), sectionIndex: 1 }, inBody, more), { ...body(8), sectionIndex: 1 });
  assert.deepEqual(afterUpdate(cell(9, 1, 2), inBody, more), cell(11, 1, 2));
  assert.deepEqual(afterUpdate(cell(1, 1, 2), inBody, more), cell(1, 1, 2));
  assert.deepEqual(afterUpdate(cell(9, 1, 6), inCell, 5), cell(9, 1, 7));
  assert.deepEqual(afterUpdate(cell(9, 2, 6), inCell, 5), cell(9, 2, 6));
});

test('the message counts all tables of contents together', () => {
  const result = (part: Partial<TableOfContentsResult>): TableOfContentsResult => ({
    ok: true, fieldId: 1, section: 0, para: 0, endPara: 0, entries: 0, added: [], removed: [], changed: 0, skipped: [], ...part,
  });
  assert.deepEqual(sumOfUpdates([
    result({ added: ['a'], changed: 2, skipped: ['x'] }), result({ added: ['b', 'c'], removed: ['d'] }), result({ ok: false, reason: 'unknownFormat', changed: 9 }),
  ]), { added: 3, changed: 2, removed: 1, skipped: ['x'], refused: 1 });
});
