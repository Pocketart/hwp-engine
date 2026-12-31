/**
 * The selection of a turned picture lies on the picture: during the rotation, after it, and while the user
 * moves the picture or changes its size. The test compares the handles with the colours on the screen.
 */
import assert from 'node:assert/strict';
import { createNewDocument, runTest } from './helpers.mjs';
import { coloursAt, drag, floatPicture, handleAt, pastePicture, pictureProps, pictures, selectPicture, settle } from './picture-helpers.mjs';

const QUARTERS = { nw: [224, 0, 0], ne: [0, 160, 0], sw: [0, 0, 224], se: [224, 192, 0] };
const WHITE = [255, 255, 255];
const isNear = (actual, expected, tolerance) => actual.every((value, i) => Math.abs(value - expected[i]) <= tolerance);

await runTest('The selection of a turned picture lies on the picture', async ({ page }) => {
  await createNewDocument(page);
  await pastePicture(page, 320, 160);
  await floatPicture(page, 15000, 18000);
  await selectPicture(page);
  const start = await pictureProps(page);

  const middle = async () => {
    const { screen } = (await pictures(page))[0];
    return { x: screen.x + screen.w / 2, y: screen.y + screen.h / 2 };
  };
  /** Each corner handle is on the corner of its quarter: its colour is inside, and the paper is outside. */
  const checkCorners = async (what) => {
    const centre = await middle();
    const points = [];
    for (const corner of Object.keys(QUARTERS)) {
      const handle = await handleAt(page, corner);
      const length = Math.hypot(handle.x - centre.x, handle.y - centre.y);
      for (const step of [-12, 12]) {
        points.push({
          x: handle.x + (handle.x - centre.x) / length * step,
          y: handle.y + (handle.y - centre.y) / length * step,
        });
      }
    }
    const colours = await coloursAt(page, points);
    Object.entries(QUARTERS).forEach(([corner, colour], i) => {
      assert.ok(isNear(colours[2 * i], colour, 12), `${what}: inside ${corner} is ${colours[2 * i]}`);
      assert.ok(isNear(colours[2 * i + 1], WHITE, 12), `${what}: outside ${corner} is ${colours[2 * i + 1]}`);
    });
  };
  const turnTo = async (angle, during) => {
    const centre = await middle();
    const from = await handleAt(page, 'rotate');
    const radius = Math.hypot(from.x - centre.x, from.y - centre.y);
    const radians = angle * Math.PI / 180;
    await drag(page, from, { x: centre.x + radius * Math.sin(radians), y: centre.y - radius * Math.cos(radians) }, during);
  };
  await checkCorners('0 degrees');

  for (const angle of [30, 90, -45, 180, 25]) {
    await turnTo(angle, () => checkCorners(`${angle} degrees, during the drag`));
    await checkCorners(`${angle} degrees`);
    // The mouse moves in whole pixels, thus the angle can be one degree off.
    const stored = (await pictureProps(page)).rotationAngle;
    assert.ok(Math.abs(((stored - angle) % 360 + 540) % 360 - 180) <= 1, `${stored}, expected ${angle}`);
  }

  // A corner keeps the ratio. A side changes one direction, and the opposite side stays in its place.
  const distance = async (a, b) => {
    const [from, to] = [await handleAt(page, a), await handleAt(page, b)];
    return Math.hypot(from.x - to.x, from.y - to.y);
  };
  const corner = await handleAt(page, 'se');
  await drag(page, corner, { x: corner.x + 40, y: corner.y + 10 }, () => checkCorners('a corner, during the drag'));
  await checkCorners('a corner');
  const [width, height] = [await distance('w', 'e'), await distance('n', 's')];
  assert.ok(width > 330 && Math.abs(width / height - 2) < 0.01, `a corner keeps the ratio: ${width} x ${height}`);

  const [side, opposite] = [await handleAt(page, 'e'), await handleAt(page, 'w')];
  const along = { x: (side.x - opposite.x) / width, y: (side.y - opposite.y) / width };
  await drag(page, side, { x: side.x - 100 * along.x, y: side.y - 100 * along.y }, () => checkCorners('a side, during the drag'));
  await checkCorners('a side');
  assert.ok(Math.abs(await distance('w', 'e') - (width - 100)) < 1, 'the side moves by 100 pixels');
  assert.ok(Math.abs(await distance('n', 's') - height) < 1, 'the height stays');
  const fixed = await handleAt(page, 'w');
  assert.ok(Math.hypot(fixed.x - opposite.x, fixed.y - opposite.y) < 1, 'the opposite side stays');

  // The frame of a move has the angle of the picture.
  const centre = await middle();
  const preview = () => page.evaluate(() => {
    const { style } = window.__inputHandler.pictureObjectRenderer.previewEl;
    return { transform: style.transform, width: parseFloat(style.width), height: parseFloat(style.height) };
  });
  const [ownWidth, ownHeight] = [await distance('w', 'e'), await distance('n', 's')];
  await drag(page, centre, { x: centre.x + 30, y: centre.y + 40 }, async () => {
    const frame = await preview();
    assert.equal(frame.transform, `rotate(${(await pictureProps(page)).rotationAngle}deg)`);
    assert.ok(Math.abs(frame.width - ownWidth) < 1 && Math.abs(frame.height - ownHeight) < 1, JSON.stringify(frame));
  });
  await checkCorners('after the move');

  const end = await pictureProps(page);
  const steps = 8;
  for (let i = 0; i < steps; i++) await page.evaluate(() => window.__inputHandler.performUndo());
  await settle(page);
  assert.deepEqual(await pictureProps(page), start, 'undo gives back the size and the place');
  for (let i = 0; i < steps; i++) await page.evaluate(() => window.__inputHandler.performRedo());
  await settle(page);
  assert.deepEqual(await pictureProps(page), end, 'redo');
  await selectPicture(page);
  await checkCorners('after redo');
  console.log('PASS: the selection lies on the turned picture');
});
