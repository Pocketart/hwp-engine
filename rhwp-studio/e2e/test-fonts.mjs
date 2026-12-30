/**
 * Shows fonts of this repository to Chrome while the browser tests run: all fonts of ttfs/redistributable, and
 * Source Sans 3. It uses the login session of macOS and copies nothing to the computer. On another system, install these
 * fonts before the tests.
 */
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../../', import.meta.url));
const folder = path.join(root, 'ttfs/redistributable');
const files = fs.readdirSync(folder, { recursive: true }).filter((file) => file.endsWith('.ttf')).sort()
  .map((file) => path.join(folder, file));
files.push(path.join(root, 'tests/fixtures/fonts/source-sans-3/SourceSans3-3.052-Regular.otf'));
const SESSION = 3;

function call(name) {
  if (process.platform !== 'darwin') return;
  const script = `ObjC.import('Foundation'); ObjC.import('CoreText');
    ObjC.bindFunction('${name}', ['bool', ['id', 'int', 'void *']]);
    ${JSON.stringify(files)}.filter((file) => !$.${name}($.NSURL.fileURLWithPath(file), ${SESSION}, null)).length`;
  return spawnSync('osascript', ['-l', 'JavaScript', '-e', script], { encoding: 'utf8' });
}

export function showTestFonts() {
  const result = call('CTFontManagerRegisterFontsForURL');
  if (result && result.status !== 0) throw new Error(`Chrome cannot see the fonts for the tests: ${result.stderr}`);
}

export function hideTestFonts() {
  call('CTFontManagerUnregisterFontsForURL');
}
