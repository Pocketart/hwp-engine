import test from 'node:test';
import { runStudioWasm } from './support/run-studio-wasm.ts';

test('undo of Backspace and Delete gives back the letter formats', t => runStudioWasm(t, 'undo-delete-format.runner.mjs'));
