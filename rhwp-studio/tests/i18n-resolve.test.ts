import test from 'node:test';
import assert from 'node:assert/strict';

import { directionOf, LANGUAGES, matchLocale } from '../src/i18n/languages.ts';
import { resolveLocale } from '../src/i18n/resolve.ts';

test('each language of a system gets the nearest language of the interface', () => {
  const expected: Record<string, string | null> = {
    'en-US': 'en', EN: 'en', 'ko-KR': 'ko', ko_KR: 'ko', 'es-MX': 'es', 'es-419': 'es', 'fr-CA': 'fr', 'de-AT': 'de',
    'pt-PT': 'pt-BR', pt: 'pt-BR', 'pt-BR': 'pt-BR', 'ar-EG': 'ar', 'ur-IN': 'ur', 'hi-IN': 'hi', 'bn-BD': 'bn',
    zh: 'zh-CN', 'zh-CN': 'zh-CN', 'zh-SG': 'zh-CN', 'zh-Hans-HK': 'zh-CN', 'zh-TW': 'zh-TW', 'zh-HK': 'zh-TW',
    'zh-MO': 'zh-TW', 'zh-Hant': 'zh-TW', 'zh-Hant-CN': 'zh-TW', 'in-ID': 'id', id: 'id', 'tr-TR': 'tr', 'vi-VN': 'vi',
    'it-IT': null, nl: null, '': null, '*': null,
  };
  for (const [tag, locale] of Object.entries(expected)) assert.equal(matchLocale(tag), locale, tag);
  assert.equal(matchLocale(null), null);
  for (const { id } of LANGUAGES) assert.equal(matchLocale(id), id);
});

test('the address decides, then the user, then the first known language of the system, then English', () => {
  assert.equal(resolveLocale({ search: '?lang=ja', stored: 'ko', system: ['fr-FR'] }), 'ja');
  assert.equal(resolveLocale({ search: '?url=a.hwp', stored: 'ko', system: ['fr-FR'] }), 'ko');
  assert.equal(resolveLocale({ search: '', stored: null, system: ['nl-NL', 'fr-FR', 'en'] }), 'fr');
  assert.equal(resolveLocale({ search: '?lang=xx', stored: 'yy', system: ['ko-KR'] }), 'ko');
  assert.equal(resolveLocale({ search: '?%%%', stored: null, system: ['nl-NL'] }), 'en');
  assert.equal(resolveLocale({}), 'en');
});

test('only Arabic and Urdu go from right to left', () => {
  assert.deepEqual(LANGUAGES.filter(({ id }) => directionOf(id) === 'rtl').map(({ id }) => id), ['ar', 'ur']);
});
