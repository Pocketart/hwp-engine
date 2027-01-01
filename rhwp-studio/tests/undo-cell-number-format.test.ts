/**
 * The comma of thousands and the decimal places in the cells of a table.
 *
 * One change of many cells is one step of undo. The browser test `cell-numbers` shows the effect in a document.
 */
import test from 'node:test';
import assert from 'node:assert/strict';

import { changeCellNumbers, changeNumber, type NumberChange } from '../src/engine/cell-numbers.ts';

const after = (text: string, change: NumberChange) => {
  const edit = changeNumber(text, change);
  return edit ? text.slice(0, edit.at) + edit.insert + text.slice(edit.at + edit.remove) : null;
};

test('the comma goes into a number and out of it', () => {
  for (const [text, change, result] of [
    ['1234567', 'separator-add', '1,234,567'], ['1,234,567', 'separator-add', null], ['12,34567', 'separator-add', '1,234,567'],
    ['999', 'separator-add', null], ['1,234,567.50', 'separator-remove', '1234567.50'], ['1234', 'separator-remove', null],
    ['1234', 'separator-toggle', '1,234'], ['1,234', 'separator-toggle', '1234'],
    ['-1234567.891', 'separator-add', '-1,234,567.891'], ['₩1234567', 'separator-add', '₩1,234,567'],
    ['1234567원', 'separator-add', '1,234,567원'], ['(1234 천원)', 'separator-add', '(1,234 천원)'], ['△1234', 'separator-add', '△1,234'],
  ] as const) assert.equal(after(text, change), result, `${text} ${change}`);
});

test('one more and one less decimal place', () => {
  for (const [text, change, result] of [
    ['12', 'decimal-add', '12.0'], ['1,234.5', 'decimal-add', '1,234.50'], ['12.3%', 'decimal-add', '12.30%'],
    ['12.34', 'decimal-remove', '12.3'], ['1,234.5', 'decimal-remove', '1,234'], ['12', 'decimal-remove', null], ['5', 'decimal-add', '5.0'],
  ] as const) assert.equal(after(text, change), result, `${text} ${change}`);
});

test('a text that is not one number stays', () => {
  for (const text of ['', '합계', '2027-01-01', '2027년', '1. 개요', '010-1234-5678', '1234 5678', '3단계']) {
    for (const change of ['separator-add', 'separator-remove', 'decimal-add', 'decimal-remove'] as const) assert.equal(after(text, change), null, `${text} ${change}`);
  }
});

test('all cells change in one step of undo, and a protected cell does not change', () => {
  const texts = [['1234'], ['합계', '5678'], ['9999']];
  const operations: any[] = [];
  const cellOf = (path: string) => { const last = JSON.parse(path).at(-1); return [last.cellIndex, last.cellParaIndex]; };
  const edit = (path: string, change: (text: string) => string) => { const [cell, para] = cellOf(path); texts[cell][para] = change(texts[cell][para]); };
  const wasm = {
    getCellPropertiesByPath: (_s: number, _p: number, _path: string, cell: number) => ({ cellProtect: cell === 2 }),
    getCellParagraphCountByPath: (_s: number, _p: number, path: string) => texts[cellOf(path)[0]].length,
    getCellParagraphLengthByPath: (_s: number, _p: number, path: string) => texts[cellOf(path)[0]][cellOf(path)[1]].length,
    getTextInCellByPath: (_s: number, _p: number, path: string) => texts[cellOf(path)[0]][cellOf(path)[1]],
    insertTextInCellByPath: (_s: number, _p: number, path: string, at: number, text: string) => edit(path, (old) => old.slice(0, at) + text + old.slice(at)),
    deleteTextInCellByPath: (_s: number, _p: number, path: string, at: number, count: number) => edit(path, (old) => old.slice(0, at) + old.slice(at + count)),
  };
  const outer = { controlIndex: 1, cellIndex: 4, cellParaIndex: 0 };
  const handler = {
    wasm,
    cursor: {
      getPosition: () => ({ sectionIndex: 0, paragraphIndex: 0, charOffset: 4, parentParaIndex: 3, controlIndex: 1, cellIndex: 4, cellPath: [outer, { controlIndex: 0, cellIndex: 0, cellParaIndex: 0 }] }),
      captureCellSelection: () => 'cells',
    },
    getSelectedCellBlock: () => ({ sec: 0, ppi: 3, ci: 1, cellIndices: [0, 1, 2], cellPath: [outer, { controlIndex: 0, cellIndex: 0, cellParaIndex: 0 }] }),
    executeOperation: (one: any) => { operations.push(one); one.operation(wasm); },
    updateCellSelection: () => {},
  };
  changeCellNumbers.call(handler, 'separator-add');
  assert.deepEqual(texts, [['1,234'], ['합계', '5,678'], ['9999']]);
  assert.equal(operations.length, 1);
  assert.equal(operations[0].kind, 'snapshot');
  changeCellNumbers.call(handler, 'separator-add');
  assert.equal(operations.length, 1, 'no step without a change');
});
