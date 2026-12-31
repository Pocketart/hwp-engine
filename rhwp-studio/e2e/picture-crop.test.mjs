/**
 * The crop of a picture in the editor. All drags are real, and the test compares the colours on the screen.
 * The picture has four quarters: red, green, blue and yellow.
 */
import assert from 'node:assert/strict';
import { createNewDocument, runTest } from './helpers.mjs';
import { coloursAt, drag, floatPicture, handleAt, pastePicture, pictureProps, pictures, reopen, selectPicture, settle } from './picture-helpers.mjs';

const [RED, GREEN, BLUE, YELLOW] = [[224, 0, 0], [0, 160, 0], [0, 0, 224], [224, 192, 0]];
const isNear = (actual, expected, tolerance) => actual.every((value, i) => Math.abs(value - expected[i]) <= tolerance);
const near = (actual, expected, tolerance, what) =>
  assert.ok(Math.abs(actual - expected) <= tolerance, `${what}: ${actual}, expected ${expected}`);

await runTest('Crop a picture', async ({ page }) => {
  const editor = (method) => page.evaluate((name) => window.__inputHandler[name](), method);
  const isActive = () => page.evaluate(() => !!document.querySelector('.picture-crop'));
  const button = (command) => page.click(`.tb-btn[data-cmd="${command}"]`);
  const undoSteps = () => page.evaluate(() => window.__inputHandler.history.undoStack.length);
  const cropHandle = (dir) => page.$eval(`.picture-crop-${dir}`, (element) => {
    const rect = element.getBoundingClientRect();
    return { x: rect.x + rect.width / 2, y: rect.y + rect.height / 2 };
  });
  const dragCrop = async (dir, dx, dy) => {
    const from = await cropHandle(dir);
    await drag(page, from, { x: from.x + dx, y: from.y + dy });
  };
  const shotOf = (name) => process.env.PICTURE_CROP_SHOTS
    ? page.screenshot({ path: `${process.env.PICTURE_CROP_SHOTS}/${name}.png` }) : undefined;

  await createNewDocument(page);
  await pastePicture(page, 320, 160);
  await floatPicture(page, 15000, 18000);
  await selectPicture(page);
  const start = await pictureProps(page);
  const steps = await undoSteps();
  const { screen } = (await pictures(page))[0];
  /** The colours at points of the full picture, in its own pixels. */
  const colours = (...points) => coloursAt(page, points.map(([x, y]) => ({
    x: screen.x + x * screen.w / 320, y: screen.y + y * screen.h / 160,
  })));

  // Escape gives back the page as it was.
  await button('insert:picture-crop');
  await settle(page);
  assert.equal(await isActive(), true, 'the button starts the crop');
  assert.equal(await page.$eval('.tb-btn[data-cmd="insert:picture-crop"]', (b) => b.getAttribute('aria-pressed')), 'true');
  assert.equal(await page.$eval('#sb-object-hint', (hint) => hint.hidden || !hint.textContent), false, 'the status bar names the keys');
  await dragCrop('w', 80, 0);
  await page.keyboard.press('Escape');
  await settle(page);
  assert.equal(await isActive(), false, 'Escape ends the crop');
  assert.deepEqual(await pictureProps(page), start, 'Escape changes nothing');
  assert.equal(await undoSteps(), steps, 'Escape makes no undo step');

  // The parts that go away stay visible, but dim.
  await button('insert:picture-crop');
  await dragCrop('w', 80, 0);
  await dragCrop('se', -40, -40);
  const [cutRed, red, green, cutYellow, yellow] = await colours([40, 40], [120, 40], [200, 40], [300, 100], [200, 100]);
  assert.ok(isNear(red, RED, 12) && isNear(green, GREEN, 12) && isNear(yellow, YELLOW, 12), 'the visible part has its colours');
  assert.ok(cutRed[0] > 60 && cutRed[0] < 160 && cutRed[0] > cutRed[1] + 40, `the cropped part is dim: ${cutRed}`);
  assert.ok(cutYellow[0] > 60 && cutYellow[0] < 160 && cutYellow[0] > cutYellow[2] + 40, `the cropped part is dim: ${cutYellow}`);
  await shotOf('crop-active');
  await page.keyboard.press('Enter');
  await settle(page);
  assert.equal(await isActive(), false, 'Enter confirms');
  const cropped = await pictureProps(page);
  near(cropped.width, 15000, 80, 'width');
  near(cropped.height, 9000, 80, 'height');
  near(cropped.horzOffset, start.horzOffset + 6000, 80, 'the visible part keeps its place');
  assert.equal(cropped.vertOffset, start.vertOffset);
  assert.deepEqual([cropped.originalWidth, cropped.originalHeight], [start.originalWidth, start.originalHeight]);
  const page1 = await colours([40, 40], [120, 40], [200, 40], [300, 100], [200, 100], [120, 100]);
  [[255, 255, 255], RED, GREEN, [255, 255, 255], YELLOW, BLUE].forEach((colour, i) => {
    assert.ok(isNear(page1[i], colour, 12), `the page after the crop, point ${i}: ${page1[i]}`);
  });
  await shotOf('crop-done');

  // One undo step for the crop, and redo.
  assert.equal(await undoSteps(), steps + 1);
  await editor('performUndo');
  await settle(page);
  assert.deepEqual(await pictureProps(page), start, 'undo');
  await editor('performRedo');
  await settle(page);
  assert.deepEqual(await pictureProps(page), cropped, 'redo');

  // A corner keeps the ratio of the visible part.
  await selectPicture(page);
  const corner = await handleAt(page, 'se');
  await drag(page, corner, { x: corner.x + 60, y: corner.y });
  const larger = await pictureProps(page);
  assert.ok(larger.width > cropped.width + 1000);
  near(larger.width / larger.height, cropped.width / cropped.height, 0.001, 'the ratio of the visible part');
  assert.equal(larger.cropLeft, cropped.cropLeft);
  await editor('performUndo');
  await settle(page);

  // The crop opens again with the full picture, and a click outside confirms the larger part.
  await selectPicture(page);
  await page.mouse.click(screen.x + screen.w * 0.6, screen.y + screen.h * 0.3, { button: 'right' });
  await settle(page);
  const item = await page.evaluateHandle(() => [...document.querySelectorAll('.context-menu .md-item, .ctx-item, [class*="context"] [data-cmd]')]
    .find((entry) => ['자르기', 'Crop'].includes(entry.textContent.trim())));
  assert.ok(item.asElement(), 'the context menu has the crop');
  await shotOf('crop-context-menu');
  await item.asElement().click();
  await settle(page);
  assert.equal(await isActive(), true, 'the context menu starts the crop');
  await dragCrop('w', -40, 0);
  await page.mouse.click(screen.x + screen.w / 2, screen.y + screen.h + 150);
  await settle(page);
  assert.equal(await isActive(), false, 'a click outside confirms');
  const wider = await pictureProps(page);
  near(wider.width, cropped.width + 3000, 80, 'the crop is smaller now');
  near(wider.horzOffset, cropped.horzOffset - 3000, 80, 'the visible part keeps its place');

  // The file keeps the crop and the full picture. The reset gives the full picture back.
  for (const format of ['Hwp', 'Hwpx']) {
    await reopen(page, format);
    const saved = await pictureProps(page);
    for (const key of ['width', 'height', 'originalWidth', 'originalHeight', 'cropLeft', 'cropTop', 'cropRight', 'cropBottom']) {
      assert.equal(saved[key], wider[key], `${key} after a save as ${format}`);
    }
  }
  await selectPicture(page);
  await button('insert:picture-crop-reset');
  await settle(page);
  const full = await pictureProps(page);
  for (const key of Object.keys(start)) near(full[key], start[key], typeof start[key] === 'boolean' ? 0 : 1, `${key} after the reset`);

  // A turned picture cannot get a crop. The user sees the reason, and nothing changes.
  await page.evaluate(() => {
    const c = window.__wasm.getPageControlLayout(0).controls.find((control) => control.type === 'image');
    window.__wasm.setPictureProperties(c.secIdx, c.paraIdx, c.controlIdx, { rotationAngle: 30 });
    window.__inputHandler.eventBus.emit('document-changed');
  });
  await settle(page);
  await button('insert:picture-crop');
  await settle(page);
  assert.equal(await isActive(), false);
  assert.match(await page.$eval('body', (body) => body.innerText), /회전한 그림은 자를 수 없습니다|rotated picture cannot be cropped/);
  console.log('PASS: crop, confirm, cancel, undo, redo, open again, save, reset');
});
