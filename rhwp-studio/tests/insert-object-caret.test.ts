import test from 'node:test';
import { runStudioWasm } from './support/run-studio-wasm.ts';

test('a new note, equation, bookmark or number goes to the caret', t => runStudioWasm(t, 'insert-object-caret.runner.mjs'));
