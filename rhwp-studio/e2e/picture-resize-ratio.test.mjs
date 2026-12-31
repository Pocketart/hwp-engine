/**
 * A drag of a corner keeps the ratio of a picture. Shift makes the width and the height free, also in
 * the middle of a drag. All drags are real: the browser gets the mouse and the keys.
 */
import assert from 'node:assert/strict';
import { createNewDocument, runTest } from './helpers.mjs';
import { drag, floatPicture, handleAt, pastePicture, pictureProps, selectPicture, settle } from './picture-helpers.mjs';

const ratio = (p) => p.width / p.height;
const near = (actual, expected, tolerance, what) =>
  assert.ok(Math.abs(actual - expected) <= tolerance, `${what}: ${actual}, expected ${expected}`);

await runTest('A corner keeps the ratio of a picture, and Shift makes it free', async ({ page }) => {
  await createNewDocument(page);
  await pastePicture(page, 320, 160);
  // First a picture in the text, as a paste gives it.
  await selectPicture(page);
  assert.equal((await pictureProps(page)).treatAsChar, true);
  const inText = await handleAt(page, 'se');
  await drag(page, inText, { x: inText.x - 60, y: inText.y });
  const smaller = await pictureProps(page);
  assert.ok(smaller.width < 24000 - 1000, `a picture in the text: ${smaller.width}`);
  near(ratio(smaller), 2, 0.001, 'a picture in the text');
  await page.evaluate(() => window.__inputHandler.performUndo());
  await floatPicture(page, 15000, 18000);
  await selectPicture(page);
  const start = await pictureProps(page);
  assert.deepEqual([start.width, start.height], [24000, 12000]);
  const zoom = await page.evaluate(() => window.__inputHandler.viewportManager.getZoom());
  const undo = async () => {
    await page.evaluate(() => window.__inputHandler.performUndo());
    await settle(page);
    assert.deepEqual(await pictureProps(page), start, 'undo gives back the size and the place');
    await selectPicture(page);
  };

  // Each corner, with a pointer that moves in one direction only.
  for (const [corner, dx, dy] of [['se', 60, 0], ['nw', 40, 0], ['ne', 0, 40], ['sw', 0, -30]]) {
    const from = await handleAt(page, corner);
    await page.mouse.move(from.x, from.y);
    await page.mouse.down();
    await page.mouse.move(from.x + dx, from.y + dy, { steps: 4 });
    await settle(page);
    const preview = await pictureProps(page);
    await page.mouse.up();
    await settle(page);
    const end = await pictureProps(page);
    assert.notEqual(end.width, start.width, `${corner} changes the size`);
    near(end.width, end.height * 2, 2, `${corner} keeps the ratio`);
    assert.deepEqual(preview, end, `${corner}: the preview shows the result`);
    await page.evaluate(() => window.__inputHandler.performUndo());
    await settle(page);
    await page.evaluate(() => window.__inputHandler.performRedo());
    await settle(page);
    assert.deepEqual(await pictureProps(page), end, `${corner}: redo`);
    await undo();
  }

  // Shift goes down and up in the middle of a drag, and the mouse does not move.
  let from = await handleAt(page, 'se');
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(from.x + 80, from.y - 20, { steps: 4 });
  await settle(page);
  near(ratio(await pictureProps(page)), 2, 0.001, 'without Shift');
  await page.keyboard.down('Shift');
  await settle(page);
  let now = await pictureProps(page);
  near(now.width, start.width + 80 * 75 / zoom, 80, 'width with Shift');
  near(now.height, start.height - 20 * 75 / zoom, 80, 'height with Shift');
  await page.keyboard.up('Shift');
  await settle(page);
  near(ratio(await pictureProps(page)), 2, 0.001, 'after Shift');
  await page.keyboard.down('Shift');
  await page.mouse.up();
  await page.keyboard.up('Shift');
  await settle(page);
  assert.deepEqual(await pictureProps(page), now, 'Shift at the end counts');
  await undo();

  // A drag can also start with Shift.
  from = await handleAt(page, 'nw');
  await page.keyboard.down('Shift');
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(from.x + 90, from.y + 10, { steps: 4 });
  await page.mouse.up();
  await page.keyboard.up('Shift');
  await settle(page);
  now = await pictureProps(page);
  near(now.width, start.width - 90 * 75 / zoom, 80, 'free width');
  near(now.height, start.height - 10 * 75 / zoom, 80, 'free height');
  await undo();

  // The handle in the middle of a side changes one direction, with and without Shift.
  for (const shift of [false, true]) {
    from = await handleAt(page, 'e');
    if (shift) await page.keyboard.down('Shift');
    await page.mouse.move(from.x, from.y);
    await page.mouse.down();
    await page.mouse.move(from.x + 50, from.y + 30, { steps: 4 });
    await page.mouse.up();
    if (shift) await page.keyboard.up('Shift');
    await settle(page);
    now = await pictureProps(page);
    near(now.width, start.width + 50 * 75 / zoom, 80, 'width of a side');
    assert.equal(now.height, start.height);
    await undo();
  }

  // The smallest size, and a drag past the opposite corner.
  from = await handleAt(page, 'se');
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(from.x - 600, from.y - 300, { steps: 4 });
  await page.mouse.up();
  await settle(page);
  now = await pictureProps(page);
  assert.deepEqual([now.width, now.height], [566, 283]);
  await undo();

  // Past the border of the page.
  const right = await page.evaluate(() => {
    const ih = window.__inputHandler;
    const content = document.querySelector('#scroll-content');
    return content.getBoundingClientRect().left + ih.virtualScroll.getPageLeftResolved(0, content.clientWidth)
      + ih.virtualScroll.getPageWidth(0);
  });
  from = await handleAt(page, 'se');
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(right + 60, from.y, { steps: 6 });
  await page.mouse.up();
  await settle(page);
  near(ratio(await pictureProps(page)), 2, 0.001, 'past the border of the page');
  await undo();

  // The status bar names Shift during the drag of a corner.
  const hint = () => page.$eval('#sb-object-hint', (element) => (element.hidden ? '' : element.textContent));
  from = await handleAt(page, 'se');
  await drag(page, from, { x: from.x + 20, y: from.y }, async () => assert.match(await hint(), /Shift/));
  assert.equal(await hint(), '');
  await undo();

  // A shape has no ratio of its own. Together with a picture, the selection keeps its ratio.
  await page.evaluate(() => {
    window.__wasm.createShapeControl({
      sectionIdx: 0, paraIdx: 0, charOffset: 0, width: 12000, height: 9000, horzOffset: 15000, vertOffset: 36000,
      treatAsChar: false, textWrap: 'InFrontOfText', shapeType: 'rectangle',
    });
    window.__inputHandler.eventBus.emit('document-changed');
  });
  await settle(page);
  const objects = () => page.evaluate(() => {
    const ih = window.__inputHandler;
    const content = document.querySelector('#scroll-content');
    const rect = content.getBoundingClientRect();
    const zoomNow = ih.viewportManager.getZoom();
    const left = rect.left + ih.virtualScroll.getPageLeftResolved(0, content.clientWidth);
    const top = rect.top + ih.virtualScroll.getPageOffset(0);
    return Object.fromEntries(window.__wasm.getPageControlLayout(0).controls.map((c) => {
      const p = ih.getObjectProperties({ sec: c.secIdx, ppi: c.paraIdx, ci: c.controlIdx, type: c.type });
      return [c.type, { width: p.width, height: p.height,
        x: left + (c.x + c.w / 2) * zoomNow, y: top + (c.y + c.h / 2) * zoomNow, right: left + (c.x + c.w) * zoomNow }];
    }));
  });
  const first = await objects();
  assert.ok(first.shape && first.image, JSON.stringify(Object.keys(first)));
  const pull = async (dx, dy) => {
    const at = await handleAt(page, 'se');
    await drag(page, at, { x: at.x + dx, y: at.y + dy });
    return objects();
  };
  const back = async () => {
    await page.evaluate(() => window.__inputHandler.performUndo());
    await settle(page);
  };
  await page.mouse.click(first.shape.right - 1, first.shape.y);
  await settle(page);
  const free = await pull(60, 0);
  near(free.shape.width, first.shape.width + 60 * 75 / zoom, 80, 'the width of the shape');
  near(free.shape.height, first.shape.height, 80, 'the height of the shape');
  await back();

  await page.mouse.click(first.shape.right - 1, first.shape.y);
  await settle(page);
  await page.keyboard.down('Shift');
  await page.mouse.click(first.image.x, first.image.y);
  await page.keyboard.up('Shift');
  await settle(page);
  assert.equal(await page.evaluate(() => window.__inputHandler.cursor.isMultiPictureSelection()), true, 'two objects are selected');
  const both = await pull(60, 0);
  assert.ok(both.image.width > first.image.width + 1000);
  near(ratio(both.image), 2, 0.001, 'the picture in the selection');
  near(ratio(both.shape), ratio(first.shape), 0.001, 'the shape in the selection');
  await back();
  console.log('PASS: a corner keeps the ratio, and Shift makes it free');
});
