import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import ko from '../src/i18n/locales/ko.ts';
import en from '../src/i18n/locales/en.ts';

const root = new URL('../', import.meta.url);
const sources = (readdirSync(new URL('src/', root), { recursive: true }) as string[])
  .filter((name) => name.endsWith('.ts') && !name.includes('i18n'))
  .map((name) => ({ name, text: readFileSync(new URL(`src/${name}`, root), 'utf8') }));

test('each text that the editor asks for is in both catalogs', () => {
  const missing: string[] = [];
  const check = (key: string, where: string): void => {
    for (const [locale, catalog] of [['ko', ko], ['en', en]] as const) if (!Object.hasOwn(catalog, key)) missing.push(`${locale} ${key} (${where})`);
  };
  let count = 0;
  for (const { name, text } of sources) {
    for (const [, key] of text.matchAll(/(?<![\w.$])t\(\s*'([\w.-]+)'\s*[,)]/g)) { count += 1; check(key, name); }
  }
  const page = readFileSync(new URL('index.html', root), 'utf8');
  for (const [, key] of page.matchAll(/data-i18n(?:-[a-z-]+)?="([^"]+)"/g)) { count += 1; check(key, 'index.html'); }
  assert.ok(count > 1500, `the test finds the texts: ${count}`);
  assert.deepEqual([...new Set(missing)], []);
});
