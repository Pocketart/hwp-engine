import test from 'node:test';
import { runStudioWasm } from './support/run-studio-wasm.ts';

test('Backspace at the start of a paragraph finds the joint after inline objects', t => runStudioWasm(t, 'merge-paragraph-joint.runner.mjs'));
