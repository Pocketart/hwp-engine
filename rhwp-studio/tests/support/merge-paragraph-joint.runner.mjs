import assert from 'node:assert/strict';
import { at, documentWith, openDocument, studio, textWithObjects } from './studio-wasm.mjs';
const { InsertTextCommand, MergeParagraphCommand, MergeParagraphInCellCommand } = await studio('engine/command.ts');
const { CommandHistory } = await studio('engine/history.ts');

const png = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4//8/AAX+Av4N70a4AAAAAElFTkSuQmCC', 'base64');
const objects = {
  footnote: wasm => wasm.insertFootnote(0, 0, 2),
  endnote: wasm => wasm.insertEndnote(0, 0, 4),
  equation: wasm => wasm.insertEquation(0, 0, 3, 'x+1', 1000, 0),
  picture: wasm => {
    const { paraIdx, controlIdx } = JSON.parse(wasm.doc.insertPicture(0, 0, 3, '[]', png, 1134, 567, 1, 1, 'png', 'inline'));
    assert.equal(paraIdx, 0);
    wasm.doc.setPictureProperties(0, 0, controlIdx, JSON.stringify({ treatAsChar: true }));
  },
};
for (const names of [[], ['footnote', 'endnote'], ['footnote'], ['endnote'], ['equation'], ['picture']]) {
  const wasm = documentWith('여섯째 sixth', '일곱째 seventh');
  for (const name of names) objects[name](wasm);
  const history = new CommandHistory();
  const texts = () => Array.from({ length: wasm.getParagraphCount(0) }, (_, para) => textWithObjects(wasm, para));
  const original = texts();
  const joint = [...original[0]].length;
  assert.equal(joint, 9 + names.length, `${names}`);
  const joined = [original.join('')];

  assert.equal(history.execute(new MergeParagraphCommand(at(0, 1)), wasm).charOffset, joint, `${names}`);
  assert.deepEqual(texts(), joined);
  history.execute(new InsertTextCommand(at(joint), 'X'), wasm);
  assert.deepEqual(texts(), [original.join('X')]);
  history.undo(wasm);
  for (let i = 0; i < 3; i++) {
    history.undo(wasm);
    assert.deepEqual(texts(), original, `${names}: undo ${i}`);
    history.redo(wasm);
    assert.deepEqual(texts(), joined, `${names}: redo ${i}`);
  }
  wasm.doc.free();
}

// The same action in a table cell with an inline picture.
const cellPath = [{ controlIndex: 0, cellIndex: 4, cellParaIndex: 0 }];
const cell = (cellParaIndex, charOffset) => ({ sectionIndex: 0, paragraphIndex: cellParaIndex, parentParaIndex: 1,
  controlIndex: 0, cellIndex: 4, cellParaIndex, charOffset });
const wasm = openDocument('tests/fixtures/issue_9146/edge_t3x3.hwpx');
const { controlIdx } = JSON.parse(wasm.doc.insertPictureInCell(0, 1, 1, JSON.stringify(cellPath), png, 1134, 567, 1, 1, 'png', 'cell-inline'));
wasm.doc.setCellPicturePropertiesByPath(0, 1, JSON.stringify(cellPath), controlIdx, JSON.stringify({ treatAsChar: true }));
wasm.splitParagraphInCell(0, 1, 0, 4, 0, 3);
wasm.insertTextInCell(0, 1, 0, 4, 1, 0, 'next');
const lengths = () => [0, 1].map(para => para < wasm.getCellParagraphCount(0, 1, 0, 4)
  ? wasm.getCellParagraphLength(0, 1, 0, 4, para, true) : null);
assert.deepEqual(lengths(), [3, 4]);
const history = new CommandHistory();
assert.equal(history.execute(new MergeParagraphInCellCommand(cell(1, 0)), wasm).charOffset, 3);
history.undo(wasm);
assert.deepEqual(lengths(), [3, 4]);

// The caret leaves a selected object at the end of the paragraph before it.
const { CursorState } = await studio('engine/cursor.ts');
const outside = documentWith('여섯째 sixth', 'last');
objects.footnote(outside);
assert.equal(new CursorState(outside).positionOutsideObject(0, 1).charOffset, 10);
console.log('OK');
