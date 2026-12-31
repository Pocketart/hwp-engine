/**
 * The search of the commands in German also finds a command by its Korean name, its English name and a name of Google Docs.
 */
import { assert, closePage, createPage, loadApp, loadHwpFile, runTest, setTestCase } from './helpers.mjs';

runTest('The search of the commands in each language', async ({ browser }) => {
  const page = await createPage(browser, 1280, 900, { languages: ['de'] });
  const catalogs = [];
  page.on('request', (request) => {
    const name = /\/i18n\/locales\/([\w-]+)\.ts/.exec(request.url())?.[1];
    if (name) catalogs.push(name);
  });
  await loadApp(page);
  await loadHwpFile(page, 'hwp_table_test.hwp');
  assert(catalogs.join() === 'de', `at the start, only the German texts load: ${catalogs}`);

  const german = await page.evaluate(async () => (await import('/src/i18n/index.ts')).t('command.page.pageNumber.label'));
  await page.click('#tb-search');
  await page.waitForSelector('.cp-input');
  await page.type('.cp-input', '쪽 번호 매기기');
  // The Korean and the English names come a moment after the search opens. The result then changes without a key.
  await page.waitForFunction((name) => document.querySelector('.cp-item-label')?.textContent === name, { timeout: 10000 }, german);
  assert([...new Set(catalogs)].sort().join() === 'de,en,ko', `the search loads the names in two more languages: ${catalogs}`);

  for (const [kind, query] of [['English', 'page numbers'], ['German', german], ['older Korean', '페이지 번호']]) {
    setTestCase(kind);
    const found = await page.evaluate((text) => {
      const input = document.querySelector('.cp-input');
      input.value = text;
      input.dispatchEvent(new Event('input', { bubbles: true }));
      return [...document.querySelectorAll('.cp-item-label')].map((label) => label.textContent);
    }, query);
    assert(found.includes(german), `"${query}" finds "${german}": ${found.slice(0, 5)}`);
  }
  await page.keyboard.press('Escape');
  await closePage(page);
}, { skipLoadApp: true });
