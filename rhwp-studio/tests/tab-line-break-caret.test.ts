import test from 'node:test';
import { runStudioWasm } from './support/run-studio-wasm.ts';

test('Tab and Shift+Enter go to the caret in a paragraph with inline objects', t => runStudioWasm(t, 'tab-line-break-caret.runner.mjs'));
