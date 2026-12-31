import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { deleteStoredAiKeys } from '../src/core/stored-ai-keys.ts';

const root = new URL('../', import.meta.url);

test('the editor has no address of an AI provider and no package of one', () => {
  const files = readdirSync(new URL('src/', root), { recursive: true, encoding: 'utf8' }).filter((path) => /\.(ts|css)$/.test(path));
  assert.ok(files.length > 200, 'the test reads the source');
  const found = files.filter((path) => /api\.anthropic\.com|api\.openai\.com|generativelanguage\.googleapis\.com|@anthropic-ai|ai-assistant/
    .test(readFileSync(new URL(`src/${path}`, root), 'utf8')));
  assert.deepEqual(found, []);
  assert.doesNotMatch(readFileSync(new URL('package.json', root), 'utf8'), /anthropic|openai/);
});

test('the start deletes the settings and the keys that the old AI panel stored', () => {
  const deleted: string[] = [];
  deleteStoredAiKeys(
    () => ({ removeItem: (key) => { deleted.push(key); } }),
    () => ({ deleteDatabase: (name) => { deleted.push(name); return {} as IDBOpenDBRequest; } }),
  );
  assert.deepEqual(deleted, ['rhwp-ai-settings', 'rhwp-ai']);
  const refuse = () => { throw new Error('no access'); };
  assert.doesNotThrow(() => deleteStoredAiKeys(refuse, refuse));
  assert.match(readFileSync(new URL('src/main.ts', root), 'utf8'), /^deleteStoredAiKeys\(\);$/m);
});
