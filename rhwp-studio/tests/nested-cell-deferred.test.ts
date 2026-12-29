import test from 'node:test';
import { runStudioWasm } from './support/run-studio-wasm.ts';

test('letters in a nested table wait for the page layout', t => runStudioWasm(t, 'nested-cell-deferred.runner.mjs'));
