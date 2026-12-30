import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));

/** Runs a script of this folder with the real engine. The script prints `OK` at its end. */
export function runStudioWasm(t: TestContext, script: string): void {
  if (!existsSync(join(here, '../../../pkg/rhwp_bg.wasm'))) {
    t.skip('No WASM package in pkg/');
    return;
  }
  const result = spawnSync(process.execPath,
    ['--experimental-transform-types', '--no-warnings', join(here, script)], { encoding: 'utf8' });
  assert.ifError(result.error);
  assert.equal(result.status, 0, `${result.stdout}\n${result.stderr}`);
  assert.match(result.stdout, /^OK$/m);
}
