import test from 'node:test';
import { runStudioWasm } from './support/run-studio-wasm.ts';

test('letters in two cells of a nested table are two undo steps', t => runStudioWasm(t, 'undo-merge-nested-cell.runner.mjs'));
