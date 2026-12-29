import assert from 'node:assert/strict';
import { at, documentWith, assertSamePages, pagesOf, studio } from './studio-wasm.mjs';
const { ApplyCharFormatCommand } = await studio('engine/command.ts');
const { CommandHistory } = await studio('engine/history.ts');

const count = 30;
const text = 'A paragraph with enough words for more than one line on the page. '.repeat(4);
const wasm = documentWith(...Array(count).fill(text));
const length = [...text].length;
// Each edit outside of a batch makes one layout, and each batch makes one layout.
let layouts = 0;
let batch = 0;
const count1 = () => { if (batch === 0) layouts++; };
for (const name of ['applyCharFormat', 'setCharShapeRuns']) {
  const original = wasm.doc[name].bind(wasm.doc);
  wasm.doc[name] = (...args) => { count1(); return original(...args); };
}
const begin = wasm.doc.beginBatch.bind(wasm.doc);
const end = wasm.doc.endBatch.bind(wasm.doc);
wasm.doc.beginBatch = () => { batch++; return begin(); };
wasm.doc.endBatch = () => { batch--; layouts++; return end(); };
const layoutsOf = run => { layouts = 0; run(); return layouts; };

const before = pagesOf(wasm);
for (const props of [{ bold: true }, { fontSize: 1600 }, { spacings: Array(7).fill(20) }, { textColor: '#0000ff' },
  { fontId: wasm.findOrCreateFontId('Noto Serif KR') }]) {
  const name = JSON.stringify(props);
  const history = new CommandHistory();
  assert.equal(layoutsOf(() => history.execute(new ApplyCharFormatCommand(at(3), at(length - 5, count - 1), props), wasm)), 1, name);
  const after = pagesOf(wasm);
  assert.notDeepEqual(after, before, name);
  assert.equal(layoutsOf(() => history.undo(wasm)), 1, name);
  assertSamePages(pagesOf(wasm), before, `${name}: undo`);
  assert.equal(layoutsOf(() => history.redo(wasm)), 1, name);
  assertSamePages(pagesOf(wasm), after, `${name}: redo`);
  history.undo(wasm);

  // The old method: one layout for each paragraph.
  for (let para = 0; para < count; para++) {
    wasm.applyCharFormat(0, para, para === 0 ? 3 : 0, para === count - 1 ? length - 5 : length, name);
  }
  assertSamePages(pagesOf(wasm), after, `${name}: the same pages as with one layout for each paragraph`);
  for (let para = 0; para < count; para++) {
    const runs = [{ startOffset: 0, endOffset: length, charShapeId: wasm.getCharShapeRuns(0, 0, 0, 1)[0].charShapeId }];
    wasm.setCharShapeRuns(0, para, 0, length, runs);
  }
  assertSamePages(pagesOf(wasm), before);
}

// If one paragraph fails, all paragraphs go back to the old format.
const apply = wasm.applyCharFormat.bind(wasm);
wasm.applyCharFormat = (sec, para, ...rest) => {
  if (para === 20) throw new Error('no format');
  return apply(sec, para, ...rest);
};
assert.throws(() => new ApplyCharFormatCommand(at(0), at(length, count - 1), { bold: true }).execute(wasm));
assertSamePages(pagesOf(wasm), before);
console.log('OK');
