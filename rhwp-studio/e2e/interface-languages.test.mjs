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
      // The outline is at the left of the edit area, and in Arabic at the right.
      ruler: Math.round(document.querySelector('#v-ruler').getBoundingClientRect().left - document.querySelector('#editor-area').getBoundingClientRect().left),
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

  setTestCase('The three tabs at the left');
  const russian = await open(browser, ['ru']);
  for (const width of [1280, 900]) {
    await russian.page.setViewport({ width, height: 900 });
    const tabs = await russian.page.evaluate(() => {
      const panel = document.querySelector('#outline-panel');
      if (!panel.checkVisibility()) document.querySelector('#outline-open').click();
      const close = panel.querySelector('.ol-head > .tb-btn').getBoundingClientRect();
      const names = [...panel.querySelectorAll('.ol-tab')];
      return { names: names.map((tab) => tab.textContent), end: Math.round(names.at(-1).getBoundingClientRect().right), close: Math.round(close.left), panel: Math.round(panel.getBoundingClientRect().right), closeEnd: Math.round(close.right) };
    });
    assert(tabs.names.length === 3 && tabs.end <= tabs.close && tabs.closeEnd <= tabs.panel, `${width} px: the panel has room for the names: ${JSON.stringify(tabs)}`);
  }

  setTestCase('The ten menus in a small window');
  for (const width of [1100, 1099, 900, 768]) {
    await russian.page.setViewport({ width, height: 900 });
    const last = await russian.page.evaluate(() => {
      const bar = document.querySelector('#menu-bar').getBoundingClientRect();
      const title = document.querySelector('#menu-bar .menu-item:last-of-type').getBoundingClientRect();
      return { bar: Math.round(bar.right), title: Math.round(title.right) };
    });
    assert(last.title <= last.bar, `${width} px: the last menu is in the window: ${JSON.stringify(last)}`);
  }
  await closePage(russian.page);

  setTestCase('The choices of the panels and of the toolbar in French');
  const french = await open(browser, ['fr']);
  await loadHwpFile(french.page, DOCUMENT);
  for (const name of ['text', 'page']) {
    await french.page.click(`#side-rail [data-panel="${name}"]`);
    const choices = await french.page.evaluate(() => {
      const panel = document.querySelector('#side-panel-host');
      const pen = document.createElement('canvas').getContext('2d');
      const lists = new Map();
      for (const tab of [...panel.querySelectorAll('[role=tab]')].filter((one) => one.checkVisibility())) {
        tab.click();
        for (const list of [...document.querySelectorAll('#side-panel-host .sp-grid select, #font-lang')].filter((one) => one.checkVisibility())) {
          const style = getComputedStyle(list);
          pen.font = `${style.fontWeight} ${style.fontSize} ${style.fontFamily}`;
          const room = list.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
          lists.set(list, [...list.options].filter((choice) => pen.measureText(choice.text).width > room + 1).map((choice) => choice.text));
        }
      }
      return { lists: lists.size, cut: [...lists.values()].flat() };
    });
    assert(choices.lists > 1 && choices.cut.length === 0, `${name}: each choice has room in its field: ${JSON.stringify(choices)}`);
  }
  await closePage(french.page);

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

  setTestCase('An Arabic comparison');
  const comparison = await arabic.page.evaluate(async () => {
    const { CompareResultWindow } = await import('/src/ui/compare-result-window.ts');
    const result = new CompareResultWindow();
    result.show({ left: { name: 'before.hwp' }, right: { name: 'after.hwp' }, diffItems: [], currentDiffIndex: 0 }, null);
    const [left, right] = [...document.querySelectorAll('.compare-inspector-pane')].map((pane) => ({
      x: pane.getBoundingClientRect().x, title: pane.querySelector('h4').textContent,
      text: getComputedStyle(pane.querySelector('h4')).direction,
      page: getComputedStyle(pane.querySelector('.compare-inspector-canvas-wrap')).direction,
    }));
    result.hide();
    return { left, right };
  });
  assert(comparison.left.title.includes('before.hwp') && comparison.left.x < comparison.right.x,
    `the left document is at the left: ${JSON.stringify(comparison)}`);
  assert(comparison.left.text === 'rtl' && comparison.left.page === 'ltr', 'its name goes from right to left, and its page does not');
  await closePage(arabic.page);

  setTestCase('The options');
  const { page } = japanese;
  await page.evaluate(() => document.querySelector('[data-cmd="tool:options"]').click());
  await page.waitForSelector('#opt-language', { visible: true });
  await page.select('#opt-language', 'ko');
  await screenshot(page, 'language-setting');
  const setting = await page.evaluate(() => ({
    lang: document.documentElement.lang,
    names: [...document.querySelectorAll('#opt-language option')].map((option) => option.textContent),
    button: !document.querySelector('#opt-language ~ button').hidden,
    tab: document.querySelector('.opt-body .dialog-tab').classList.contains('active'),
  }));
  assert(setting.lang === 'ja' && setting.button, 'the open interface keeps its language and offers a restart');
  assert(setting.names[0].includes('日本語') && setting.names.includes('العربية') && setting.names.length === 18,
    `the system is first, then 17 names: ${setting.names}`);
  assert(setting.tab, 'the language is in the first tab');
  await page.select('#opt-language', 'system');
  await page.keyboard.press('Escape');

  setTestCase('The lists of the top bar and of the menu Tools');
  await page.click('#language-button');
  await screenshot(page, 'language-list');
  const list = await page.evaluate(() => {
    const read = (selector) => [...document.querySelectorAll(`${selector} [data-language]`)]
      .map((item) => `${item.textContent.trim()}${item.getAttribute('aria-checked') === 'true' ? ' ✓' : ''}`);
    return {
      bar: read('#language-list'), menu: read('#language-menu'), visible: document.querySelector('#language-list').checkVisibility(),
      fits: document.querySelector('#language-list').getBoundingClientRect().right <= innerWidth,
    };
  });
  assert(list.visible && list.fits, 'the globe opens the list in the window');
  assert(list.bar.length === 18 && list.bar[0].endsWith('✓') && list.bar.filter((name) => name.endsWith('✓')).length === 1,
    `the system is first and has the mark: ${list.bar}`);
  assert(list.bar.join() === list.menu.join(), 'the menu Tools has the same list');
  await page.keyboard.press('Escape');

  const pick = (where, language) => page.evaluate((selector) => document.querySelector(selector).click(), `${where} [data-language="${language}"]`);
  const restarted = async (action) => {
    await Promise.all([page.waitForNavigation({ waitUntil: 'domcontentloaded' }), action()]);
    await page.waitForFunction(() => window.__wasm?.pageCount > 0 && !!window.__canvasView, { timeout: 60000 });
    return page.evaluate(() => ({
      lang: document.documentElement.lang,
      menu: document.querySelector('#menu-bar .menu-item').innerText.trim(),
      file: window.__wasm.fileName,
      pages: window.__wasm.pageCount,
      stored: localStorage.getItem('rhwp-locale'),
    }));
  };
  const prompts = [];
  page.on('dialog', (dialog) => { prompts.push(dialog.type()); void dialog.accept(); });

  // An unsaved change stops the restart until the user decides.
  await page.evaluate(() => window.__eventBus.emit('document-mutated', 'test'));
  await pick('#language-list', 'ko');
  await page.waitForSelector('.modal-overlay');
  assert(await page.evaluate(() => document.documentElement.lang) === 'ja', 'the editor asks before it closes a changed document');
  await page.keyboard.press('Escape');
  await page.waitForFunction(() => !document.querySelector('.modal-overlay'));
  const kept = await page.evaluate(() => ({ pages: window.__wasm.pageCount, stored: localStorage.getItem('rhwp-locale') }));
  assert(kept.pages > 0 && kept.stored === null, `a cancel keeps the document and the former language: ${JSON.stringify(kept)}`);

  await pick('#language-menu', 'ko');
  await page.waitForSelector('.modal-overlay');
  const korean = await restarted(() => page.evaluate(async () => {
    const { t } = await import('/src/i18n/index.ts');
    const label = t('dialog.unsavedChanges.discardBtn.text');
    [...document.querySelectorAll('.modal-overlay button')].find((button) => button.textContent === label).click();
  }));
  assert(korean.lang === 'ko' && korean.menu.startsWith('파일'), `the editor starts in the chosen language: ${JSON.stringify(korean)}`);

  setTestCase('The same document after the restart');
  const opened = await page.evaluate(async (name) => {
    const bytes = new Uint8Array(await (await fetch(`/samples/${name}`)).arrayBuffer());
    const fileHandle = await (await navigator.storage.getDirectory()).getFileHandle(name, { create: true });
    const writable = await fileHandle.createWritable();
    await writable.write(bytes);
    await writable.close();
    const done = new Promise((resolve) => window.__eventBus.on('open-document-bytes:done', resolve));
    window.__eventBus.emit('open-document-bytes', { bytes, fileName: name, fileHandle, requestId: 'restart' });
    return { ...(await done), pages: window.__wasm.pageCount };
  }, DOCUMENT);
  assert(opened.ok, `the file opens: ${JSON.stringify(opened)}`);
  await page.waitForFunction(async () => {
    const { listRecentDocs } = await import('/src/recent/recent-store.ts');
    return (await listRecentDocs()).some((recent) => recent.handle);
  });
  const german = await restarted(() => pick('#language-list', 'de'));
  assert(german.lang === 'de' && german.stored === 'de' && german.menu.startsWith('Datei'), `without a change, the editor does not ask: ${JSON.stringify(german)}`);
  assert(german.file === DOCUMENT && german.pages === opened.pages, `the document opens again: ${german.file}, ${german.pages} pages`);
  assert(prompts.length === 0, `the browser does not ask a second time: ${prompts}`);
}, { skipLoadApp: true });
