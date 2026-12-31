/**
 * The interface in the language of the system: Japanese and Arabic. The page of a document is the same in each language.
 */
import { assert, closePage, createPage, loadApp, loadHwpFile, runTest, screenshot, setTestCase } from './helpers.mjs';

const DOCUMENT = 'hwp_table_test.hwp';

/** What a user sees at the start, and the catalogs that the editor loaded. */
async function open(browser, languages) {
  const page = await createPage(browser, 1280, 900, { languages });
  const catalogs = [];
  page.on('request', (request) => {
    const name = /\/i18n\/locales\/([\w-]+)\.ts/.exec(request.url())?.[1];
    if (name) catalogs.push(name);
  });
  const errors = [];
  page.on('pageerror', (error) => errors.push(error.message));
  await loadApp(page);
  const shown = await page.evaluate(async () => {
    const { t } = await import('/src/i18n/index.ts');
    const menu = document.querySelector('#menu-bar .menu-item');
    const box = menu.getBoundingClientRect();
    const labels = [...document.querySelectorAll('.md-label[data-i18n]')];
    // Korean in each language: the styles and the fonts of the document, sample letters, and the notice for Hancom.
    const texts = [...document.querySelectorAll('#menu-bar *, #icon-toolbar *, #style-bar *, #status-bar *')]
      .filter((element) => !element.closest('#style-name, #font-name, .sb-ga, [data-i18n$=".sample"], [lang="ko"]'))
      .flatMap((element) => [
        ...[...element.childNodes].filter((node) => node.nodeType === Node.TEXT_NODE).map((node) => node.nodeValue),
        element.title, element.getAttribute('aria-label') ?? '',
      ]);
    return {
      lang: document.documentElement.lang,
      dir: document.documentElement.dir,
      waiting: document.documentElement.hasAttribute('data-texts'),
      menu: menu.innerText.trim(),
      menuAtRight: box.left > innerWidth / 2,
      wrong: labels.filter((label) => label.textContent.trim() !== t(label.dataset.i18n).trim()).map((label) => label.dataset.i18n),
      korean: texts.filter((text) => /[\uac00-\ud7a3]/.test(text)).map((text) => text.trim()),
      wider: document.documentElement.scrollWidth > innerWidth,
    };
  });
  return { page, catalogs, errors, shown };
}

/** The dots of the first page, and its place. */
async function paintedPage(page) {
  await loadHwpFile(page, DOCUMENT);
  return page.evaluate(async () => {
    const canvas = window.__canvasView.canvasPool.getCanvas(0);
    const bytes = canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height).data;
    const digest = await crypto.subtle.digest('SHA-256', bytes);
    const { left, top, width, height } = canvas.getBoundingClientRect();
    return {
      dots: [...new Uint8Array(digest)].map((byte) => byte.toString(16).padStart(2, '0')).join(''),
      place: [left, top, width, height].map(Math.round).join(' '),
      ruler: Math.round(document.querySelector('#v-ruler').getBoundingClientRect().left),
    };
  });
}

runTest('Languages of the interface', async ({ browser }) => {
  setTestCase('Japanese');
  const japanese = await open(browser, ['ja-JP', 'en-US']);
  assert(japanese.shown.lang === 'ja' && japanese.shown.dir === 'ltr', `lang=ja dir=ltr: ${JSON.stringify(japanese.shown)}`);
  assert(japanese.shown.menu.startsWith('ファイル'), `the first menu is in Japanese: ${japanese.shown.menu}`);
  assert(japanese.catalogs.join() === 'ja', `only the Japanese catalog loads: ${japanese.catalogs}`);
  await screenshot(japanese.page, 'language-ja');

  setTestCase('Arabic');
  const arabic = await open(browser, ['ar-EG']);
  assert(arabic.shown.lang === 'ar' && arabic.shown.dir === 'rtl', `lang=ar dir=rtl: ${JSON.stringify(arabic.shown)}`);
  assert(arabic.shown.menu.startsWith('ملف') && arabic.shown.menuAtRight, `the first menu is in Arabic at the right: ${arabic.shown.menu}`);
  assert(arabic.catalogs.join() === 'ar', `only the Arabic catalog loads: ${arabic.catalogs}`);

  for (const [name, { shown, errors }] of Object.entries({ japanese, arabic })) {
    assert(!shown.waiting, `${name}: the texts are visible`);
    assert(shown.wrong.length === 0, `${name}: each menu item has the text of the catalog: ${shown.wrong}`);
    assert(shown.korean.length === 0, `${name}: no Korean text is in the interface: ${shown.korean.join(' | ')}`);
    assert(!shown.wider, `${name}: the interface is not wider than the window`);
    assert(errors.length === 0, `${name}: no error at the start: ${errors.join(' | ')}`);
  }

  setTestCase('The page of the document');
  const [left, right] = [await paintedPage(japanese.page), await paintedPage(arabic.page)];
  await screenshot(arabic.page, 'language-ar');
  assert(left.dots === right.dots, 'the page has the same dots from left to right and from right to left');
  assert(left.ruler === right.ruler, `the ruler stays at the left: ${left.ruler} and ${right.ruler}`);

  setTestCase('An Arabic menu');
  await arabic.page.click('#menu-bar .menu-item:nth-child(2)');
  const gaps = await arabic.page.evaluate(() => [...document.querySelectorAll('#menu-bar .md-shortcut')]
    .filter((keys) => keys.checkVisibility()).map((keys) => {
      const [name, text] = [document.createRange(), document.createRange()];
      name.selectNodeContents(keys.closest('.md-item').querySelector('.md-label'));
      text.selectNodeContents(keys);
      return name.getBoundingClientRect().left - text.getBoundingClientRect().right;
    }));
  assert(gaps.length > 5 && Math.min(...gaps) >= 28, `the keys are at the left of the names, with a space: ${gaps.map(Math.round)}`);
  await closePage(arabic.page);

  setTestCase('The setting');
  const { page } = japanese;
  const choose = async (value) => {
    await page.evaluate(() => window.__eventBus && document.querySelector('[data-cmd="tool:options"]').click());
    await page.waitForSelector('#opt-language');
    await page.select('#opt-language', value);
  };
  await choose('ko');
  await screenshot(page, 'language-setting');
  const setting = await page.evaluate(() => ({
    lang: document.documentElement.lang,
    names: [...document.querySelectorAll('#opt-language option')].map((option) => option.textContent),
    button: !document.querySelector('#opt-language ~ button').hidden,
  }));
  assert(setting.lang === 'ja' && setting.button, 'the open interface keeps its language and offers a restart');
  assert(setting.names[0].includes('日本語') && setting.names.includes('العربية') && setting.names.length === 18,
    `the system is first, then 17 names: ${setting.names}`);

  // An unsaved change stops the restart until the user decides.
  await page.evaluate(() => window.__eventBus.emit('document-mutated', 'test'));
  await page.evaluate(() => document.querySelector('#opt-language ~ button').click());
  await page.waitForFunction(() => document.querySelectorAll('.modal-overlay').length === 2);
  assert(await page.evaluate(() => document.documentElement.lang) === 'ja', 'the editor asks before it closes a changed document');
  await page.keyboard.press('Escape');
  await page.waitForFunction(() => document.querySelectorAll('.modal-overlay').length === 1);
  assert(await page.evaluate(() => window.__wasm.pageCount > 0 && document.documentElement.lang === 'ja'), 'a cancel keeps the document');

  const prompts = [];
  page.on('dialog', (dialog) => { prompts.push(dialog.type()); void dialog.accept(); });
  await page.evaluate(() => document.querySelector('#opt-language ~ button').click());
  await page.waitForFunction(() => document.querySelectorAll('.modal-overlay').length === 2);
  await Promise.all([
    page.waitForNavigation({ waitUntil: 'domcontentloaded' }),
    page.evaluate(async () => {
      const { t } = await import('/src/i18n/index.ts');
      const label = t('dialog.unsavedChanges.discardBtn.text');
      [...document.querySelectorAll('.modal-overlay button')].find((button) => button.textContent === label).click();
    }),
  ]);
  await page.waitForFunction(() => !!window.__wasm && !!window.__canvasView, { timeout: 60000 });
  const after = await page.evaluate(() => ({
    lang: document.documentElement.lang,
    menu: document.querySelector('#menu-bar .menu-item').innerText.trim(),
  }));
  assert(after.lang === 'ko' && after.menu.startsWith('파일'), `the editor starts in the chosen language: ${JSON.stringify(after)}`);
  assert(prompts.length === 0, `the browser does not ask a second time: ${prompts}`);
}, { skipLoadApp: true });
