import test from 'node:test';
import { runStudioWasm } from './support/run-studio-wasm.ts';

test('a letter in a nested table keeps the pages, or the page layout waits', t => runStudioWasm(t, 'nested-cell-deferred.runner.mjs'));
