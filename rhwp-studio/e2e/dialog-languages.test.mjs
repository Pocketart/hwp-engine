/**
 * The dialogs for the table of contents, the cross references, the columns, a new number, the shape of the comments and the
 * bookmarks in five languages with long words: no text is cut, and each choice has room in its field. In Arabic, the dialogs
 * go from right to left, but the preview of the columns stays as the page is, and a width stays `0.12 mm`.
 */
import { assert, closePage, createPage, loadApp, openSampleInStandardEditor, runTest, screenshot, setTestCase } from './helpers.mjs';

const DIALOGS = ['tool:contents', 'insert:cross-reference', 'page:col-settings', 'page:new-page-num', 'insert:memo-shape', 'insert:bookmark'];

/** Runs in the page: the number of the texts in the dialog, and those that do not fit. */
function look() {
  const dialog = [...document.querySelectorAll('.modal-overlay')].at(-1).firstElementChild;
  const edge = dialog.getBoundingClientRect();
  const pen = document.createElement('canvas').getContext('2d');
  const write = (element) => { const { fontWeight, fontSize, fontFamily } = getComputedStyle(element); pen.font = `${fontWeight} ${fontSize} ${fontFamily}`; };
  const cut = [];
  for (const list of [...dialog.querySelectorAll('select')].filter((one) => one.checkVisibility())) {
    write(list);
    const { paddingLeft, paddingRight } = getComputedStyle(list);
    const room = list.clientWidth - parseFloat(paddingLeft) - parseFloat(paddingRight);
    cut.push(...[...list.options].map(({ text }) => text).filter((text) => pen.measureText(text).width > room + 1));
  }
  const texts = [...dialog.querySelectorAll('.sp-label, .sp-check span, .sp-option span, .sp-heading, .sp-color-name, .column-size-name, button')]
    .filter((one) => one.checkVisibility() && one.textContent.trim());
  for (const one of texts) {
    const range = document.createRange();
    range.selectNodeContents(one);
    const { left, right } = range.getBoundingClientRect();
    if (left < edge.left || right > edge.right || (one.scrollWidth > one.clientWidth + 1 && getComputedStyle(one).display !== 'inline')) cut.push(one.textContent);
  }
  return { texts: texts.length, cut, direction: getComputedStyle(dialog).direction };
}

runTest('The new dialogs in other languages', async ({ browser }) => {
  for (const language of ['de', 'fr', 'ru', 'hi', 'ar']) {
    const page = await createPage(browser, 1280, 1000, { languages: [language] });
    await loadApp(page);
    await openSampleInStandardEditor(page, 'contents_and_references/hancom-mac.hwpx');
    for (const command of DIALOGS) {
      setTestCase(`${language}: ${command}`);
      await page.evaluate((id) => { window.__inputHandler.dispatcher.dispatch(id); }, command);
      await page.waitForSelector('.modal-overlay', { visible: true });
      if (command === 'page:col-settings') {
        // The last shape has two columns of different widths. The line between them has its own fields.
        await page.evaluate(() => {
          [...document.querySelectorAll('.column-dialog input[type="radio"]')].at(-1).click();
          [...document.querySelectorAll('.column-dialog .sp-check input')].at(-1).click();
        });
        const preview = await page.$$eval('.column-preview-text', (columns) => columns.map((one) => { const { left, width } = one.getBoundingClientRect(); return [left, width]; }));
        assert(preview.length === 2 && preview[0][0] < preview[1][0] && preview[0][1] > preview[1][1], `the narrow column is at the right of the preview: ${JSON.stringify(preview)}`);
      }
      // Each kind of target has its own list of contents.
      const kinds = command === 'insert:cross-reference' ? await page.$eval('.form-dialog select', (list) => [...list.options].map(({ value }) => value)) : [''];
      for (const kind of kinds) {
        if (kind) await page.select('.form-dialog select', kind);
        const seen = await page.evaluate(look);
        assert(seen.texts > 2 && seen.cut.length === 0, `each text has room${kind && ` for ${kind}`}: ${JSON.stringify(seen)}`);
        assert(seen.direction === (language === 'ar' ? 'rtl' : 'ltr'), `the dialog has the direction of the language: ${seen.direction}`);
      }
      const widths = await page.$$eval('.modal-overlay option', (all) => all.filter(({ text }) => /^[\d.]+ mm$/.test(text)).map((one) => getComputedStyle(one).unicodeBidi));
      assert(language !== 'ar' || widths.every((bidi) => bidi === 'plaintext'), `a width is 0.12 mm, not mm 0.12: ${widths.length} choices`);
      if (language === 'ar') await screenshot(page, `dialog-ar-${command.replace(':', '-')}`);
      await page.keyboard.press('Escape');
      await page.waitForFunction(() => !document.querySelector('.modal-overlay'));
    }
    await closePage(page);
  }
}, { skipLoadApp: true });
