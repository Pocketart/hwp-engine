import test from 'node:test';
import assert from 'node:assert/strict';

import { formatMessage, getLocale, hasTranslation, registerCatalog, resetCatalogs, setLocale, t } from '../src/i18n/core.ts';

test.afterEach(resetCatalogs);

test('a text comes from the current language, then from English, and at last it is the key', () => {
  assert.equal(getLocale(), 'en');
  assert.equal(t('menu.open'), 'menu.open');
  registerCatalog('en', { 'menu.open': 'Open', 'menu.pages': '{n} pages' });
  registerCatalog('ja', { 'menu.open': '開く' });
  setLocale('ja');
  assert.equal(t('menu.open'), '開く');
  assert.equal(t('menu.pages', { n: 3 }), '3 pages');
  assert.equal(t('menu.other'), 'menu.other');
  assert.ok(hasTranslation('menu.open'));
  assert.ok(!hasTranslation('menu.pages'));
});

test('a placeholder gets its value, and stays if it has none', () => {
  assert.equal(formatMessage('{n}쪽', { n: 12 }), '12쪽');
  assert.equal(formatMessage('{a}/{b}', { a: 1, b: 2 }), '1/2');
  assert.equal(formatMessage('{missing}', { other: 1 }), '{missing}');
  assert.equal(formatMessage('{value}', { value: undefined }), 'undefined');
  assert.equal(formatMessage('no placeholder'), 'no placeholder');
});
