import test from 'node:test';
import { runStudioWasm } from './support/run-studio-wasm.ts';

test('a letter format on a body selection makes one layout', t => runStudioWasm(t, 'body-format-batch.runner.mjs'));
