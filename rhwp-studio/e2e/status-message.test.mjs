/** The status bar shows only short messages, and each one goes away. The name of the file is at the top, and the pages are at the left. */
import { writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { assert, createNewDocument, loadApp, runTest } from './helpers.mjs';

const message = (page) => page.$eval('#sb-message', (one) => one.textContent);
const gone = async (page) => page.waitForFunction(() => document.getElementById('sb-message').textContent === '', { timeout: 9000 }).then(() => true, () => false);

runTest('Status messages', async ({ page }) => {
  await loadApp(page);
  await createNewDocument(page);
  assert(await message(page) === '', 'a new document has no message');

  await page.$eval('#file-input', (input) => { input.dataset.skipUnsavedGuard = 'true'; });
  await (await page.$('#file-input')).uploadFile(fileURLToPath(new URL('../../samples/basic/KTX.hwp', import.meta.url)));
  await page.waitForFunction(() => document.getElementById('sb-message').textContent.startsWith('KTX.hwp'), { timeout: 30000 });
  const pages = await page.evaluate(() => window.__wasm.pageCount);
  assert((await message(page)).includes(String(pages)), `the end of the opening has a message: ${await message(page)}`);
  assert(await gone(page), 'it goes away');
  assert((await page.$eval('#sb-page', (one) => one.textContent)).includes(String(pages)), 'the pages stay at the left');

  const broken = join(tmpdir(), 'broken.hwp');
  writeFileSync(broken, 'not a document');
  await (await page.$('#file-input')).uploadFile(broken);
  await page.waitForFunction(() => document.getElementById('sb-message').textContent.includes('실패'), { timeout: 30000 });
  assert(await gone(page), 'the message of a fault goes away');
}, { skipLoadApp: true });
