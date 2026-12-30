import assert from 'node:assert/strict';
import { documentWith, textWithObjects } from './studio-wasm.mjs';

const text = '둘째 문단 second words';
const notes = {
  footnote: [wasm => caret => wasm.insertFootnote(0, 0, caret, true), 'footnoteNumber'],
  endnote: [wasm => caret => wasm.insertEndnote(0, 0, caret, true), 'endnoteNumber'],
  equation: [wasm => caret => wasm.insertEquation(0, 0, caret, 'x', 1000, 0, true), null],
};
for (const [name, [make, number]] of Object.entries(notes)) {
  const wasm = documentWith(text);
  const insert = make(wasm);
  insert(2);
  assert.equal(textWithObjects(wasm), '둘째* 문단 second words');
  const second = insert(7);
  assert.equal(textWithObjects(wasm), '둘째* 문단 *second words', name);
  assert.ok(second.ok);
  if (number) assert.equal(second[number], 2);
  // Directly before the first object, and directly after it.
  const before = insert(2);
  const after = insert(4);
  assert.equal(textWithObjects(wasm), '둘째*** 문단 *second words', name);
  assert.equal(after.controlIdx, before.controlIdx + 2, `${name}: the old object is between the two new objects`);
  if (number) assert.deepEqual([before[number], after[number]], [1, 3]);
  wasm.doc.free();
}

// A bookmark and a new number have no place of their own in the line.
for (const caret of [0, 2, 3, 7, 10]) {
  const wasm = documentWith(text);
  wasm.insertFootnote(0, 0, 2);
  const expected = caret > 2 ? caret - 1 : caret;
  const controlsThere = () => JSON.parse(wasm.doc.getControlTextPositions(0, 0)).filter(place => place === expected).length;
  const before = controlsThere();
  assert.ok(wasm.addBookmark(0, 0, caret, 'mark', true).ok);
  assert.equal(wasm.getBookmarks()[0].charPos, expected, `bookmark at caret ${caret}`);
  assert.ok(JSON.parse(wasm.insertNewNumber(0, 0, caret, 5)).ok);
  assert.equal(controlsThere(), before + 2, `the bookmark and the number at caret ${caret}`);
  assert.equal(textWithObjects(wasm), '둘째* 문단 second words');
  wasm.doc.free();
}
console.log('OK');
