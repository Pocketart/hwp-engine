/**
 * The crop of pictures in documents of Hancom's program: in a table cell with an older crop, in a nested
 * table, and in a header. One undo step gives the page back as it was.
 */
import assert from 'node:assert/strict';
import { createNewDocument, openSampleInStandardEditor, runTest } from './helpers.mjs';
import { drag, handleAt, pictureProps, pictures, selectPicture, settle } from './picture-helpers.mjs';

const near = (actual, expected, tolerance, what) =>
  assert.ok(Math.abs(actual - expected) <= tolerance, `${what}: ${actual}, expected ${expected}`);
const CASES = [
  { file: '20250130-hongbo-no.hwp', place: 'a cell, with a crop of the file', find: (c) => c.cellPath?.length === 1 && c.w > 100 },
  { file: 'exam_social.hwp', place: 'a nested cell', find: (c) => c.cellPath?.length === 2 },
  { file: 'HWP5-nopassword-123456.hwp', place: 'a header', find: (c) => c.headerFooter?.kind === 'header' && c.w > 100 },
];

await runTest('Crop a picture in a cell, in a nested cell and in a header', async ({ page }) => {
  for (const { file, place, find } of CASES) {
    // A new document first: the next file must not ask for the changes of the last one.
    await createNewDocument(page);
    await openSampleInStandardEditor(page, file);
    await settle(page);
    const index = (await pictures(page)).findIndex(find);
    assert.ok(index >= 0, `${place}: the picture is on the page`);
    await selectPicture(page, index);
    assert.equal(await page.evaluate(() => window.__inputHandler.cursor.isInPictureObjectSelection()), true, `${place}: selected`);
    const before = await pictureProps(page, index);
    const { screen, ...onPage } = (await pictures(page))[index];
    await page.click('.tb-btn[data-cmd="insert:picture-crop"]');
    await settle(page);
    // The frame of the crop lies on the part that the page shows.
    const frame = await page.$eval('.picture-crop-window', (element) => {
      const { x, y, width, height } = element.getBoundingClientRect();
      return { x, y, w: width, h: height };
    });
    for (const key of ['x', 'y', 'w', 'h']) near(frame[key], screen[key], 1, `${place}: the frame, ${key}`);
    // A small picture has only the handles at the corners.
    const corner = await page.$eval('.picture-crop-se', (element) => {
      const rect = element.getBoundingClientRect();
      return { x: rect.x + rect.width / 2, y: rect.y + rect.height / 2 };
    });
    await drag(page, corner, { x: corner.x - screen.w / 4, y: corner.y });
    await page.keyboard.press('Enter');
    await settle(page);
    const after = await pictureProps(page, index);
    near(after.width / before.width, 0.75, 0.02, `${place}: width`);
    near(after.height, before.height, 1, `${place}: height`);
    assert.ok(after.cropRight > before.cropRight, `${place}: the file has the crop`);
    assert.deepEqual([after.cropLeft, after.cropTop], [before.cropLeft, before.cropTop], `${place}: the other sides`);
    await page.evaluate(() => window.__inputHandler.performUndo());
    await settle(page);
    assert.deepEqual(await pictureProps(page, index), before, `${place}: undo`);
    const back = (await pictures(page))[index];
    for (const key of ['x', 'y', 'w', 'h']) near(back[key], onPage[key], 0.2, `${place}: the page after undo, ${key}`);

    if (place === 'a nested cell') {
      await selectPicture(page, index);
      const from = await handleAt(page, 'se');
      await drag(page, from, { x: from.x - 12, y: from.y });
      const small = await pictureProps(page, index);
      assert.ok(small.width < before.width - 100, `${place}: the corner changes the size`);
      near(small.width / small.height, before.width / before.height, 0.02, `${place}: the corner keeps the ratio`);
    }
    console.log(`PASS: ${place}`);
  }
});
