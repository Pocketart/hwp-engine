import assert from 'node:assert/strict';
import { at, documentWith, openDocument, studio, textWithObjects } from './studio-wasm.mjs';
const { InsertLineBreakCommand, InsertTabCommand, InsertTextCommand } = await studio('engine/command.ts');
const { CommandHistory } = await studio('engine/history.ts');

for (const withNotes of [true, false]) {
  const wasm = documentWith('여섯째 sixth');
  if (withNotes) {
    wasm.insertFootnote(0, 0, 2);
    wasm.insertEndnote(0, 0, 4);
  }
  const original = textWithObjects(wasm);
  assert.equal(original, withNotes ? '여섯*째 *sixth' : '여섯째 sixth');
  for (let caret = 0; caret <= [...original].length; caret++) {
    for (const [Command, letter] of [[InsertTabCommand, '\t'], [InsertLineBreakCommand, '\n']]) {
      const history = new CommandHistory();
      history.execute(new InsertTextCommand(at(caret), 'x'), wasm);
      const typed = textWithObjects(wasm);
      history.undo(wasm);
      const expected = [...original];
      expected.splice(caret, 0, letter);
      for (let i = 0; i < 2; i++) {
        if (i === 0) assert.equal(history.execute(new Command(at(caret)), wasm).charOffset, caret + 1);
        else history.redo(wasm);
        assert.equal(textWithObjects(wasm), expected.join(''), `caret ${caret}, notes ${withNotes}`);
        assert.equal(textWithObjects(wasm).replace(letter, 'x'), typed, 'the same place as a letter');
        history.undo(wasm);
        assert.equal(textWithObjects(wasm), original, `undo at caret ${caret}`);
      }
    }
  }
}

// A table cell with an inline picture between two letters.
const png = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4//8/AAX+Av4N70a4AAAAAElFTkSuQmCC', 'base64');
const cellPath = [{ controlIndex: 0, cellIndex: 4, cellParaIndex: 0 }];
const path = JSON.stringify(cellPath);
const wasm = openDocument('tests/fixtures/issue_9146/edge_t3x3.hwpx');
const { controlIdx } = JSON.parse(wasm.doc.insertPictureInCell(0, 1, 1, path, png, 1134, 567, 1, 1, 'png', 'cell-inline'));
wasm.doc.setCellPicturePropertiesByPath(0, 1, path, controlIdx, JSON.stringify({ treatAsChar: true }));
const cellText = () => wasm.getTextInCellByPath(0, 1, path, 0, wasm.getCellParagraphLengthByPath(0, 1, path));
assert.equal(cellText(), '30');
for (const [caret, place] of [[0, 0], [1, 1], [2, 1], [3, 2]]) {
  for (const [Command, letter] of [[InsertTabCommand, '\t'], [InsertLineBreakCommand, '\n']]) {
    const history = new CommandHistory();
    history.execute(new Command({ sectionIndex: 0, paragraphIndex: 0, parentParaIndex: 1, controlIndex: 0, cellIndex: 4,
      cellParaIndex: 0, cellPath, charOffset: caret }), wasm);
    assert.equal(cellText(), `${'30'.slice(0, place)}${letter}${'30'.slice(place)}`, `cell, caret ${caret}`);
    history.undo(wasm);
    assert.equal(cellText(), '30');
    assert.equal(wasm.getCellParagraphLengthByPath(0, 1, path, true), 3);
  }
}
console.log('OK');
