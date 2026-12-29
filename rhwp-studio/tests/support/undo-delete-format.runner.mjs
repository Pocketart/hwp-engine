import assert from 'node:assert/strict';
import { at, documentWith, openDocument, assertSamePages, pagesOf, studio } from './studio-wasm.mjs';
const { DeleteTextCommand, ApplyCharFormatCommand } = await studio('engine/command.ts');
const { CommandHistory } = await studio('engine/history.ts');

/** Deletes letters 4 to 8 of `plainWORDplain` and checks the formats after undo. */
function check(wasm, pos, read) {
  const history = new CommandHistory();
  // The word has two formats, so quick deletions join letters of different formats.
  history.execute(new ApplyCharFormatCommand(pos(5), pos(7), { bold: true, textColor: '#ff0000' }), wasm);
  history.execute(new ApplyCharFormatCommand(pos(7), pos(9), { fontSize: 2400 }), wasm);
  const before = JSON.stringify(read());
  const pages = pagesOf(wasm);
  for (const [direction, offsets] of [
    ['backward', [8, 7, 6, 5]], ['forward', [5, 5, 5, 5]], ['backward', [5]], ['forward', [7]],
  ]) {
    for (const offset of offsets) history.execute(new DeleteTextCommand(pos(offset), 1, direction), wasm);
    const deleted = JSON.stringify(read());
    assert.notEqual(deleted, before);
    history.undo(wasm);
    assert.equal(JSON.stringify(read()), before, `${direction} ${offsets}: all letters come back in one step`);
    assertSamePages(pagesOf(wasm), pages, `${direction} ${offsets}: the pages are the same`);
    history.redo(wasm);
    assert.equal(JSON.stringify(read()), deleted);
    history.undo(wasm);
    assert.equal(JSON.stringify(read()), before);
  }
}

const body = documentWith('plainWORDplain', 'next');
check(body, offset => at(offset), () => [body.getTextRange(0, 0, 0, body.getParagraphLength(0, 0)),
  body.getCharShapeRuns(0, 0, 0, body.getParagraphLength(0, 0))]);

for (const [file, cell] of [
  ['tests/fixtures/issue_9146/edge_t3x3.hwpx', { sectionIndex: 0, paragraphIndex: 0, parentParaIndex: 1, controlIndex: 0,
    cellIndex: 4, cellParaIndex: 0, cellPath: [{ controlIndex: 0, cellIndex: 4, cellParaIndex: 0 }] }],
  ['samples/2022년 국립국어원 업무계획.hwp', null],
]) {
  const wasm = openDocument(file);
  const pos = cell ?? (await import('./nested-cells.mjs')).nestedCells[0];
  const path = JSON.stringify(pos.cellPath);
  const length = () => wasm.getCellParagraphLengthByPath(0, pos.parentParaIndex, path);
  if (length() > 0) wasm.deleteTextInCellByPath(0, pos.parentParaIndex, path, 0, length());
  wasm.insertTextInCellByPath(0, pos.parentParaIndex, path, 0, 'plainWORDplain');
  check(wasm, charOffset => ({ ...pos, charOffset }), () => [
    wasm.getTextInCellByPath(0, pos.parentParaIndex, path, 0, length()),
    wasm.getCharShapeRunsInCellByPath(0, pos.parentParaIndex, path, 0, length())]);
}
console.log('OK');
