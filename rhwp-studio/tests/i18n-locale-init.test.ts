import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import vm from 'node:vm';

import { directionOf, LANGUAGES } from '../src/i18n/languages.ts';
import { resolveLocale } from '../src/i18n/resolve.ts';

const studio = join(import.meta.dirname, '..');
const script = readFileSync(join(studio, 'public', 'locale-init.js'), 'utf8');

/** Runs the script of the page with an address, a choice of the user and the languages of the system. */
function start(search: string, stored: string | null, languages: readonly string[], catalogs?: Record<string, string>) {
  const attributes: Record<string, string> = {};
  const written: string[] = [];
  const root = { lang: '', dir: '', setAttribute: (name: string, value: string) => { attributes[name] = value; } };
  vm.runInNewContext(script, {
    URLSearchParams,
    location: { search },
    navigator: { languages },
    localStorage: {
      getItem: (key: string) => {
        assert.equal(key, 'rhwp-locale');
        return stored;
      },
    },
    document: {
      documentElement: root,
      currentScript: { dataset: catalogs ? { catalogs: JSON.stringify(catalogs) } : {} },
      write: (markup: string) => written.push(markup),
    },
  });
  return { root, attributes, written };
}

test('the script of the page and the program decide the same language and direction', () => {
  const tags = [...LANGUAGES.map(({ id }) => id), 'zh', 'zh-HK', 'zh-Hant', 'zh-Hans-HK', 'zh-SG', 'pt-PT', 'es-MX', 'in-ID',
    'ko_KR', 'EN', 'it', 'nl-NL', '', 'xx'];
  const sources = tags.flatMap((tag) => [
    { search: `?lang=${tag}`, stored: 'ja', system: ['fr'] },
    { search: '', stored: tag, system: ['fr'] },
    { search: '', stored: null, system: ['nl', tag, 'ru'] },
    { search: '', stored: null, system: [tag] },
  ]);
  for (const source of sources) {
    const { root } = start(source.search, source.stored, source.system);
    const locale = resolveLocale(source);
    assert.deepEqual({ lang: root.lang, dir: root.dir }, { lang: locale, dir: directionOf(locale) }, JSON.stringify(source));
  }
});

test('the script loads the catalog of the language, and hides the Korean texts only in another language', () => {
  const catalogs = { ko: '/assets/texts/ko-1.js', ja: '/assets/texts/ja-1.js' };
  const japanese = start('', null, ['ja-JP'], catalogs);
  assert.deepEqual(japanese.written, ['<script type="module" crossorigin src="/assets/texts/ja-1.js"></script>']);
  assert.deepEqual(japanese.attributes, { 'data-texts': 'waiting' });
  const korean = start('', null, ['ko-KR'], catalogs);
  assert.deepEqual(korean.written, ['<script type="module" crossorigin src="/assets/texts/ko-1.js"></script>']);
  assert.deepEqual(korean.attributes, {});
  assert.deepEqual(start('', null, ['ja-JP']).written, []);
});

test('the page runs the script before the first paint', () => {
  const html = readFileSync(join(studio, 'index.html'), 'utf8');
  const script = html.indexOf('<script src="/locale-init.js"></script>');
  assert.ok(script > 0 && script < html.indexOf('/src/style.css') && script < html.indexOf('/src/main.ts'));
});
