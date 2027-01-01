import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { LANGUAGES } from '../src/i18n/languages.ts';
import { faultsOf, languages, missingKeys, readCatalog } from '../texts.mjs';
import { fillPage } from '../vite-i18n.ts';

type Catalog = Record<string, string>;
const english: Catalog = await readCatalog('en');

test('each language has a catalog', () => {
  assert.deepEqual([...languages].sort(), LANGUAGES.map(({ id }) => id).sort());
});

for (const language of languages as string[]) {
  test(`the catalog ${language} has each text, only known keys, all placeholders and no Korean letters`, async () => {
    const texts: Catalog = await readCatalog(language);
    assert.deepEqual(missingKeys(english, texts), [], `${language} has no text for these keys. docs/BUILDING.md tells how to add them`);
    assert.deepEqual(faultsOf(language, english, texts), []);
  });
}

test('the check finds each kind of fault', () => {
  const original = { a: '{p1} pages', b: 'Bold 가', c: 'Open' };
  assert.deepEqual(faultsOf('ja', original, { a: '{p1} ページ', b: '太字 가' }), []);
  assert.equal(faultsOf('ja', original, { a: 'ページ' }).length, 1);
  assert.equal(faultsOf('ja', original, { c: '열기' }).length, 1);
  assert.equal(faultsOf('ja', original, { c: ' ' }).length, 1);
  assert.equal(faultsOf('ja', original, { d: 'x' }).length, 1);
  assert.deepEqual(faultsOf('ko', original, { c: '열기' }), []);
  assert.deepEqual(missingKeys(original, { a: 'x' }), ['b', 'c']);
});

test('only samples of letters and the name of a style are Korean in the English catalog', () => {
  const words = Object.values(english).flatMap((text) => text.match(/[\uac00-\ud7a3]{2,}/g) ?? []);
  assert.deepEqual([...new Set(words)], ['한글', '개요']);
});

test('no text has a word that only a developer knows', async () => {
  for (const language of languages as string[]) {
    const wrong = Object.entries(await readCatalog(language) as Catalog)
      .filter(([, text]) => /stable_id|\bIR\b|\bMap\b|identity\b|snapshotId|fallback/.test(text)).map(([key, text]) => `${key}: ${text}`);
    assert.deepEqual(wrong, [], language);
  }
});

test('the Indonesian and Turkish menus have one capital letter, as the English menus', async () => {
  const names = /^(Word|Hancom|Latin|Hangul|Esc|Shift|Ctrl|Cmd|Mac|Language)$/;
  for (const language of ['id', 'tr']) {
    const wrong = Object.entries(await readCatalog(language) as Catalog).filter(([key, text]) => /^(command|menu)\..*label$/i.test(key)
      && text.split(/ [-–—] /).some((part) => (part.match(/(?<=\p{L}[^.]*)(?<!\p{L})\p{Lu}\p{Ll}+/gu) ?? []).some((word) => !names.test(word))));
    assert.deepEqual(wrong, [], language);
  }
});

/** The longest part that two texts have in common. */
function commonPart(a: string, b: string): string {
  let best = '';
  for (let start = 0; start < a.length; start++) {
    while (start + best.length < a.length && b.includes(a.slice(start, start + best.length + 1))) best = a.slice(start, start + best.length + 1);
  }
  return best;
}

test('the commands for the commas between the thousands have other names than those for the decimal places', async () => {
  for (const language of languages as string[]) {
    const texts = await readCatalog(language) as Catalog;
    const of = (name: string) => texts[`command.table.${name}.label`].toLowerCase();
    const names = ['separatorAdd', 'separatorRemove', 'decimalAdd', 'decimalRemove'].map(of);
    assert.equal(new Set([...names, texts['dialog.endnoteShape.checkboxRow.label'].toLowerCase()]).size, 5, `${language}: ${names}`);
    // The menu above them has the word for the comma. In Korean, Hancom's program calls it 자릿점 in the commands.
    const word = of('thousandSep');
    const has = names.map((name) => (language === 'ko' ? name.includes('자릿점') : commonPart(word, name).length > word.length / 2));
    assert.deepEqual(has, [true, true, false, false], `${language}: ${names}`);
  }
});

test('a table of contents and a cross reference have the words of the editor for a hyperlink, a caption and a number', async () => {
  const pairs = [
    ['dialog.contents.links', 'dialog.hyperlink.show.title'], ['dialog.crossReference.link', 'dialog.hyperlink.show.title'],
    ['dialog.crossReference.text.caption', 'ui.objectPanel.caption'], ['dialog.contents.equations', 'dialog.equationProps.buildBasicPanel.label.x1d74f5'],
    ['dialog.crossReference.headingNumber', 'dialog.contents.headings'], ['dialog.newNumber.kind.table', 'command.table.create.tooltip'],
    ['dialog.newNumber.kind.picture', 'command.insert.image.tooltip'], ['dialog.newNumber.kind.footnote', 'command.insert.footnote.label'],
  ];
  const wrong: string[] = [];
  for (const language of languages as string[]) {
    // Hancom's program says 개요 번호 for the number of a heading.
    if (language === 'ko') continue;
    const texts = await readCatalog(language) as Catalog;
    for (const [key, word] of pairs) {
      // The end of a word can change: гиперссылка, гиперссылки.
      if (commonPart(texts[key].toLowerCase(), texts[word].toLowerCase()).length < texts[word].length / 2) wrong.push(`${language} ${key}: ${texts[key]}, not ${texts[word]}`);
    }
  }
  assert.deepEqual(wrong, []);
});

test('a catalog imports nothing, because the main file waits for it', () => {
  for (const language of languages as string[]) {
    const source = readFileSync(join(import.meta.dirname, '..', 'src', 'i18n', 'locales', `${language}.ts`), 'utf8');
    assert.doesNotMatch(source, /^\s*import\b/m, language);
  }
});

test('the build puts the texts of a catalog into the page', () => {
  const page = `<button title="old" data-i18n-title="a.tip" data-i18n="a.text"><b>x</b>old</button>
<label data-i18n="a.text">
  old
</label><input title="old" data-i18n-title="a.other"><i data-i18n="a.text"></i>`;
  const filled = fillPage(page, { 'a.tip': 'say "hi"', 'a.text': 'A < B' });
  assert.equal(filled, `<button title="say &quot;hi&quot;" data-i18n-title="a.tip" data-i18n="a.text"><b>x</b>old</button>
<label data-i18n="a.text">A &lt; B</label><input title="old" data-i18n-title="a.other"><i data-i18n="a.text"></i>`);
});
