import test from 'node:test';
import { runStudioWasm } from './support/run-studio-wasm.ts';

test('the caret after undo of deleted letters counts an emoji as one letter', t => runStudioWasm(t, 'undo-delete-caret.runner.mjs'));
