import test from 'node:test';
import assert from 'node:assert/strict';

const store = new Map<string, string>();
Object.defineProperty(globalThis, 'localStorage', {
  configurable: true,
  value: {
    getItem: (key: string) => store.get(key) ?? null,
    setItem: (key: string, value: string) => { store.set(key, value); },
    removeItem: (key: string) => { store.delete(key); },
  },
});
Object.defineProperty(globalThis.navigator, 'languages', { value: ['nl-NL', 'fr-CA'], configurable: true });

const { getLocale, LANGUAGES, loadCatalog, t } = await import('../src/i18n/index.ts');
const { chooseLanguage, chosenLanguage, languageChoices, setLanguageRestart, switchLanguage } = await import('../src/ui/language-setting.ts');

test('the first start uses the first language of the system that the interface has', () => {
  assert.equal(getLocale(), 'fr');
  assert.equal(chosenLanguage(), 'system');
});

test('the list has the system first, then each language under its own name', () => {
  const choices = languageChoices();
  assert.equal(choices[0].value, 'system');
  assert.ok(choices[0].label.includes('Français'));
  assert.deepEqual(choices.slice(1), LANGUAGES.map(({ id, name }) => ({ value: id, label: name })));
  assert.equal(LANGUAGES.length, 17);
});

test('a choice is stored and needs a restart only if the language changes', () => {
  const text = t('menu.file.label');
  assert.equal(chooseLanguage('ar'), true);
  assert.equal(chosenLanguage(), 'ar');
  assert.equal(t('menu.file.label'), text, 'the open interface keeps its language');
  assert.equal(chooseLanguage('fr'), false);
  assert.equal(chooseLanguage('system'), false);
  assert.equal(store.size, 0, 'the system decides again');
});

test('a language of the lists restarts the editor, and the former choice stays if the user keeps the document', async () => {
  let restarts = 0;
  let closes = false;
  setLanguageRestart(async () => { restarts += 1; return closes; });
  await switchLanguage('ja');
  assert.deepEqual([restarts, chosenLanguage()], [1, 'system']);
  closes = true;
  await switchLanguage('ja');
  assert.deepEqual([restarts, chosenLanguage()], [2, 'ja']);
  await switchLanguage('fr');
  assert.deepEqual([restarts, chosenLanguage()], [2, 'fr'], 'the interface is in this language, so it does not restart');
  chooseLanguage('system');
});

test('another catalog can load later', async () => {
  const { hasTranslation } = await import('../src/i18n/index.ts');
  const key = 'dialog.language.title';
  assert.ok(!hasTranslation(key, 'ko'));
  await loadCatalog('ko');
  assert.ok(hasTranslation(key, 'ko'));
});
