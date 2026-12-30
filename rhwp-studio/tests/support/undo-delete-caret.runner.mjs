import assert from 'node:assert/strict';
import { at, documentWith, studio, textOf } from './studio-wasm.mjs';
const { DeleteTextCommand, InsertTextCommand } = await studio('engine/command.ts');
const { CommandHistory } = await studio('engine/history.ts');

const original = '😀둘째😀🎉끝';
for (const [direction, offsets, caret, expected] of [
  ['backward', [0], 1, '😀X둘째😀🎉끝'],
  ['forward', [0], 1, '😀X둘째😀🎉끝'],
  // Two quick deletions are one undo step.
  ['backward', [4, 3], 5, '😀둘째😀🎉X끝'],
  ['forward', [3, 3], 5, '😀둘째😀🎉X끝'],
]) {
  const wasm = documentWith(original);
  const history = new CommandHistory();
  for (const offset of offsets) history.execute(new DeleteTextCommand(at(offset), 1, direction), wasm);
  const position = history.undo(wasm);
  assert.equal(textOf(wasm), original);
  assert.equal(history.canUndo(), false, 'one undo step');
  assert.equal(position.charOffset, caret, direction);
  history.execute(new InsertTextCommand(position, 'X'), wasm);
  assert.equal(textOf(wasm), expected);
  wasm.doc.free();
}
console.log('OK');
