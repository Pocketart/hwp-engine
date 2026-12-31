import test from 'node:test';
import { codeOnly } from './support/source-guard.ts';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const toolbar = readFileSync(new URL('../src/ui/toolbar.ts', import.meta.url), 'utf8');

test('The line spacing that a person types has the limit of format:line-spacing-increase: 500 %', () => {
  assert.match(codeOnly(toolbar), /const clamped = Math\.min\(500, num\);/);
  const format = readFileSync(new URL('../src/command/commands/format.ts', import.meta.url), 'utf8');
  assert.match(codeOnly(format), /const newValue = Math\.min\(500, current \+ 10\);/);
});
