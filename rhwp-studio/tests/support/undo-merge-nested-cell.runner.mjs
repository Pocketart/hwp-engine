import assert from 'node:assert/strict';
import { openDocument, studio } from './studio-wasm.mjs';
import { nestedCells, nestedFile, nestedText } from './nested-cells.mjs';
const { DeleteTextCommand, InsertTextCommand } = await studio('engine/command.ts');
const { CommandHistory } = await studio('engine/history.ts');

const wasm = openDocument(nestedFile);
const [first, second] = nestedCells;
const texts = () => nestedCells.map(pos => nestedText(wasm, pos));
const original = texts();
assert.deepEqual(original, ['말뭉치 구축량', '국어문화학교 교육인원']);
const caret = (pos, charOffset) => ({ ...pos, charOffset });

for (const [name, commands] of [
  ['typed letters', () => [new InsertTextCommand(caret(first, 0), '1'), new InsertTextCommand(caret(second, 1), '2')]],
  ['Backspace', () => [new DeleteTextCommand(caret(first, 1), 1, 'backward'), new DeleteTextCommand(caret(second, 0), 1, 'backward')]],
  ['Delete', () => [new DeleteTextCommand(caret(first, 1), 1, 'forward'), new DeleteTextCommand(caret(second, 1), 1, 'forward')]],
]) {
  const history = new CommandHistory();
  const [one, two] = commands();
  history.execute(one, wasm);
  const between = texts();
  history.execute(two, wasm);
  history.undo(wasm);
  assert.deepEqual(texts(), between, `${name}: the first undo changes only the second cell`);
  assert.equal(history.canUndo(), true, name);
  history.undo(wasm);
  assert.deepEqual(texts(), original, name);
  assert.equal(history.canUndo(), false, name);
}

// Quick letters in one inner cell are one undo step.
const history = new CommandHistory();
history.execute(new InsertTextCommand(caret(second, 0), '1'), wasm);
history.execute(new InsertTextCommand(caret(second, 1), '2'), wasm);
assert.equal(texts()[1], `12${original[1]}`);
history.undo(wasm);
assert.equal(history.canUndo(), false);
assert.deepEqual(texts(), original);
console.log('OK');
