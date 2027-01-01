import assert from 'node:assert/strict';
import { openDocument, assertSamePages, pagesOf, studio } from './studio-wasm.mjs';
const { DeleteTextCommand, InsertTextCommand, deleteTextWithMutationEffects, insertTextWithMutationEffects,
  replaceTextWithMutationEffects } = await studio('engine/command.ts');
const { CommandHistory } = await studio('engine/history.ts');

/** Tables in tables. Each path goes to a cell with text, at two and at three levels. */
function nestedDocument() {
  const wasm = openDocument();
  for (let para = 0; para < 12; para++) {
    wasm.insertText(0, para, 0, 'before');
    wasm.splitParagraph(0, para, 6);
  }
  const table = JSON.parse(wasm.doc.createTable(0, 5, 0, 2, 2));
  const paths = [];
  let path = [{ controlIndex: table.controlIdx, cellIndex: 1, cellParaIndex: 0 }];
  for (let depth = 0; depth < 2; depth++) {
    wasm.createTableInCellByPath(0, table.paraIdx, path, 0, { rowCount: 2, colCount: 2 });
    const inner = cellIndex => [...path, { controlIndex: 0, cellIndex, cellParaIndex: 0 }];
    paths.push(inner(2));
    path = inner(1);
  }
  const positions = paths.map(cellPath => ({ sectionIndex: 0, paragraphIndex: 0, parentParaIndex: table.paraIdx,
    ...cellPath[0], cellPath, charOffset: 0 }));
  for (const pos of positions) wasm.insertTextInCellByPath(0, pos.parentParaIndex, JSON.stringify(pos.cellPath), 0, 'inner');
  return { wasm, positions };
}
const at = (pos, charOffset) => ({ ...pos, charOffset });
const rect = (wasm, pos) => JSON.stringify(wasm.getCursorRectByPath(0, pos.parentParaIndex, JSON.stringify(pos.cellPath), pos.charOffset));

// The deferred edits, and the same edits with the immediate layout.
const soon = nestedDocument();
const full = nestedDocument();
assert.deepEqual(soon.positions.map(pos => pos.cellPath.length), [2, 3]);
const long = 'eight ab';
for (const pos of soon.positions) {
  const path = JSON.stringify(pos.cellPath);
  const parent = pos.parentParaIndex;
  let caret = 2;
  const steps = [
    [() => insertTextWithMutationEffects(soon.wasm, at(pos, 2), 'x'),
      () => full.wasm.insertTextInCellByPath(0, parent, path, 2, 'x'), 3],
    // Composition of a syllable replaces the letter each time.
    ...['ㅎ', '하', '한'].map((letter, i) => [() => replaceTextWithMutationEffects(soon.wasm, at(pos, 3), i ? 1 : 0, letter),
      () => { if (i) full.wasm.deleteTextInCellByPath(0, parent, path, 3, 1); full.wasm.insertTextInCellByPath(0, parent, path, 3, letter); }, 4]),
    [() => deleteTextWithMutationEffects(soon.wasm, at(pos, 1), 1),
      () => full.wasm.deleteTextInCellByPath(0, parent, path, 1, 1), 1],
    // More lines make the cell higher.
    ...Array.from({ length: 20 }, () => [() => insertTextWithMutationEffects(soon.wasm, at(pos, 1), long),
      () => full.wasm.insertTextInCellByPath(0, parent, path, 1, long), 1 + long.length]),
  ];
  let flowChanges = 0;
  let keptPages = 0;
  for (const [edit, sameEdit, offset] of steps) {
    const effects = edit();
    sameEdit();
    caret = offset;
    assert.equal(effects.paginationCompleted, !effects.documentPaginationPending);
    if (effects.documentPaginationPending) {
      assert.equal(effects.needsIdleFlush, true, 'the page layout waits');
    } else {
      // A letter that keeps the lines keeps the pages, so nothing waits.
      keptPages++;
      assert.equal(effects.flowChanged, false);
      assertSamePages(pagesOf(soon.wasm), pagesOf(full.wasm), 'the pages without a flush');
    }
    if (effects.flowChanged) {
      flowChanges++;
    } else {
      assert.equal(rect(soon.wasm, at(pos, caret)), rect(full.wasm, at(pos, caret)), 'the caret before the flush');
    }
    soon.wasm.flushDeferredPagination();
    assert.equal(rect(soon.wasm, at(pos, caret)), rect(full.wasm, at(pos, caret)), 'the caret after the flush');
    assertSamePages(pagesOf(soon.wasm), pagesOf(full.wasm), 'the pages after the flush');
  }
  assert.ok(flowChanges > 0);
  assert.ok(keptPages > 0);
}

// Undo and redo of commands, without a flush between them. A saved file has the letter.
const history = new CommandHistory();
const [pos] = soon.positions;
const before = pagesOf(soon.wasm);
history.execute(new InsertTextCommand(at(pos, 0), 'z'), soon.wasm);
const first = history.consumeLastExecutionEffects();
assert.equal(first.paginationCompleted, !first.documentPaginationPending);
assert.deepEqual(soon.wasm.doc.exportHwpx(), (() => {
  full.wasm.insertTextInCellByPath(0, pos.parentParaIndex, JSON.stringify(pos.cellPath), 0, 'z');
  return full.wasm.doc.exportHwpx();
})());
history.execute(new DeleteTextCommand(at(pos, 1), 1, 'backward'), soon.wasm);
history.undo(soon.wasm);
history.undo(soon.wasm);
soon.wasm.flushDeferredPagination();
assertSamePages(pagesOf(soon.wasm), before);
history.redo(soon.wasm);
soon.wasm.flushDeferredPagination();
assertSamePages(pagesOf(soon.wasm), pagesOf(full.wasm));

// An engine without the function uses the immediate layout.
soon.wasm.doc.replaceTextInCellByPathDeferredPagination = undefined;
const effects = replaceTextWithMutationEffects(soon.wasm, at(pos, 0), 1, 'y');
assert.deepEqual(effects, {
  documentPaginationPending: false, flowChanged: false, paginationCompleted: true,
  cellParagraph: { sectionIndex: 0, paragraphIndex: pos.parentParaIndex, cellPath: JSON.stringify(pos.cellPath) },
});
assert.equal(soon.wasm.getTextInCellByPath(0, pos.parentParaIndex, JSON.stringify(pos.cellPath), 0, 2)[0], 'y');

// The editor completes the layout when it is idle, also in a long document. A group of letters
// makes one flush.
const { InputHandler } = await studio('engine/input-handler.ts');
const { DeferredPaginationRunner } = await studio('engine/deferred-pagination-runner.ts');
const timers = new Map();
let nextTimer = 1;
globalThis.setTimeout = callback => { timers.set(nextTimer, callback); return nextTimer++; };
globalThis.clearTimeout = timer => timers.delete(timer);
const runTimers = () => { for (const [timer, callback] of [...timers]) { timers.delete(timer); callback(); } };
let flushes = 0;
let shown = 0;
const none = { ok: true, status: 'none', revision: 0, fragmentsProcessed: 0, pageCount: 252 };
const editor = Object.create(InputHandler.prototype);
Object.assign(editor, {
  deferredPaginationPending: false, deferredPaginationNeedsIdleFlush: false, deferredPaginationFlushTimer: null,
  wasm: { pageCount: 252, documentGeneration: 1, flushDeferredPagination: () => { flushes++; }, beginDeferredPagination: () => none,
    cancelDeferredPagination: () => false },
  cursor: { invalidateFocusedCellCursorGeometry() {} }, eventBus: { emit: name => { shown += name === 'document-changed'; } },
});
editor.deferredPaginationRunner = new DeferredPaginationRunner(editor.wasm, () => {}, () => editor.fallbackFromResumablePagination());
const letter = { documentPaginationPending: true, flowChanged: false, paginationCompleted: false };
const type = effects => {
  if (!editor.prepareTextMutationBeforeCursor(effects)) editor.scheduleDeferredPaginationFlush();
};
for (let i = 0; i < 5; i++) type({ ...letter, needsIdleFlush: true });
assert.equal(flushes, 0);
runTimers();
assert.equal(flushes, 1);
assert.equal(shown, 0, 'a key that waits comes between the layout and the pages');
runTimers();
assert.equal(shown, 1);
assert.equal(editor.hasDeferredPaginationPending(), false);
// A higher cell: the engine has no job in steps, so the editor also uses the flush.
type({ ...letter, flowChanged: true, needsIdleFlush: true });
runTimers();
assert.equal(flushes, 2);
assert.equal(shown, 1);
runTimers();
assert.equal(shown, 2);
// Two layouts before the pages need the pages one time. The pages of a closed document need no work.
for (let i = 0; i < 2; i++) { type({ ...letter, flowChanged: true, needsIdleFlush: true }); editor.fallbackFromResumablePagination(); }
runTimers();
assert.deepEqual([flushes, shown], [4, 3]);
type({ ...letter, flowChanged: true, needsIdleFlush: true });
runTimers();
editor.wasm.documentGeneration++;
runTimers();
assert.deepEqual([flushes, shown], [5, 3]);
// A table in the body keeps the page limit.
type(letter);
runTimers();
assert.equal(flushes, 5);
console.log('OK');
