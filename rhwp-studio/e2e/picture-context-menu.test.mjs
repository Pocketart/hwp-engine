/**
 * The right-click menu of a picture. A right click selects the picture below the pointer. The menu changes the
 * place beside the text, the order, the file, the description and the caption, each with one undo step.
 */
import assert from 'node:assert/strict';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createNewDocument, runTest, typeText } from './helpers.mjs';
import { chooseInMenu, clickCell, coloursAt, pastePicture, pictureProps, pictures, settle } from './picture-helpers.mjs';

const near = (actual, expected, tolerance, what) =>
  assert.ok(Math.abs(actual - expected) <= tolerance, `${what}: ${actual}, expected ${expected}`);
const isNear = (actual, expected) => actual.every((value, i) => Math.abs(value - expected[i]) <= 12);

await runTest('The right-click menu of a picture', async ({ page }) => {
  const editor = async (method) => {
    await page.evaluate((name) => window.__inputHandler[name](), method);
    await settle(page);
  };
  const middle = async (index = 0) => {
    const { screen } = (await pictures(page))[index];
    return { x: screen.x + screen.w / 2, y: screen.y + screen.h / 2 };
  };
  const openMenu = async (point) => {
    await page.mouse.click(point.x, point.y, { button: 'right' });
    await settle(page);
  };
  const entries = () => page.evaluate(() => [...document.querySelectorAll('.context-menu > .md-item, .context-menu > .md-sub')]
    .map((row) => ({ name: row.firstChild.textContent.trim(), disabled: row.classList.contains('disabled') })));
  const isDisabled = async (name) => {
    const entry = (await entries()).find((row) => row.name === name);
    assert.ok(entry, `the menu has ${name}: ${JSON.stringify((await entries()).map((row) => row.name))}`);
    return entry.disabled;
  };
  const checked = () => page.evaluate(() => [...document.querySelectorAll('.context-menu .md-item.checked')]
    .map((row) => row.firstChild.textContent.trim()));
  const steps = () => page.evaluate(() => window.__inputHandler.history.undoStack.length);
  const isSelected = () => page.evaluate(() => window.__inputHandler.cursor.isInPictureObjectSelection());
  const closeMenu = async () => { await page.keyboard.press('Escape'); await settle(page); };
  const names = await page.evaluate(async () => {
    const { t } = await import('/src/i18n/index.ts');
    const keys = {
      crop: 'command.insert.pictureCrop.label', replace: 'command.insert.pictureReplace.label',
      save: 'command.insert.pictureSave.label', description: 'command.insert.pictureDescription.label',
      wrap: 'menu.context.pictureWrap', order: 'menu.context.pictureOrder', turn: 'menu.context.pictureTurn',
      inText: 'menu.context.pictureWrap.InText', square: 'menu.context.pictureWrap.Square',
      front: 'menu.context.pictureWrap.InFrontOfText', between: 'menu.context.pictureWrap.TopAndBottom', caption: 'menu.context.caption',
    };
    return Object.fromEntries(Object.entries(keys).map(([name, key]) => [name, t(key)]));
  });

  await createNewDocument(page);
  await typeText(page, 'abc ');
  await pastePicture(page, 200, 100);
  assert.equal(await isSelected(), false);

  // The right click selects the picture. A right click on the text ends the selection.
  await openMenu(await middle());
  assert.equal(await isSelected(), true, 'the right click selects the picture');
  assert.equal(await isDisabled(names.crop), false);
  assert.equal(await isDisabled(names.order), true, 'a picture in the text has no order');
  assert.deepEqual(await checked(), [names.inText]);
  if (process.env.PICTURE_MENU_SHOTS) {
    const sub = await page.evaluateHandle((name) => [...document.querySelectorAll('.context-menu .md-sub')]
      .find((row) => row.firstChild.textContent.trim() === name), names.wrap);
    await sub.asElement().hover();
    await settle(page);
    await page.screenshot({ path: `${process.env.PICTURE_MENU_SHOTS}/context-menu.png` });
  }

  // The picture leaves the text and stays at its place on the page.
  const start = (await pictures(page))[0];
  const startProps = await pictureProps(page);
  let count = await steps();
  await chooseInMenu(page, names.wrap, names.front);
  const floating = (await pictures(page))[0];
  assert.equal((await pictureProps(page)).treatAsChar, false);
  for (const key of ['x', 'y', 'w', 'h']) near(floating[key], start[key], 1, `the place on the page, ${key}`);
  assert.equal(await steps(), count + 1, 'one undo step');
  await editor('performUndo');
  assert.deepEqual(await pictureProps(page), startProps, 'undo');
  await editor('performRedo');
  assert.equal((await pictureProps(page)).treatAsChar, false, 'redo');

  // Back to the text.
  await openMenu(await middle());
  assert.deepEqual(await checked(), [names.front]);
  await chooseInMenu(page, names.wrap, names.inText);
  assert.equal((await pictureProps(page)).treatAsChar, true);
  await openMenu(await middle());
  await chooseInMenu(page, names.wrap, names.front);

  // Two pictures that overlap: the menu changes which one is in front.
  await page.evaluate(() => {
    const wasm = window.__wasm;
    const c = wasm.getPageControlLayout(0).controls.find((control) => control.type === 'image');
    const canvas = document.createElement('canvas');
    canvas.width = 200;
    canvas.height = 100;
    const g = canvas.getContext('2d');
    g.fillStyle = '#102030';
    g.fillRect(0, 0, 200, 100);
    const data = Uint8Array.from(atob(canvas.toDataURL('image/png').split(',')[1]), (char) => char.charCodeAt(0));
    const props = wasm.getPictureProperties(c.secIdx, c.paraIdx, c.controlIdx);
    const place = { treatAsChar: false, textWrap: 'InFrontOfText', horzRelTo: 'Paper', vertRelTo: 'Paper', horzAlign: 'Left', vertAlign: 'Top' };
    wasm.setPictureProperties(c.secIdx, c.paraIdx, c.controlIdx, { ...place, horzOffset: 12000, vertOffset: 20000 });
    const made = wasm.insertPicture(0, c.paraIdx, 0, '', data, props.width, props.height, 200, 100, 'png', '', 15000, 24000);
    wasm.setPictureProperties(0, made.paraIdx, made.controlIdx, { ...place, horzOffset: 15000, vertOffset: 24000 });
    window.__inputHandler.eventBus.emit('document-changed');
  });
  await settle(page);
  const [below, above] = (await pictures(page)).sort((a, b) => a.y - b.y);
  assert.ok(below && above);
  const overlap = { x: above.screen.x + 10, y: above.screen.y + 10 };
  const colour = async () => (await coloursAt(page, [overlap]))[0];
  assert.ok(!isNear(await colour(), [16, 32, 48]), `the other picture is in front: ${await colour()}`);
  const orderNames = await page.evaluate(async () => {
    const { t } = await import('/src/i18n/index.ts');
    return ['Front', 'Back'].map((place) => t(`command.insert.arrange${place}.registryLabel`));
  });
  await openMenu({ x: above.screen.x + above.screen.w - 5, y: above.screen.y + above.screen.h - 5 });
  assert.equal(await isDisabled(names.order), false);
  count = await steps();
  await chooseInMenu(page, names.order, orderNames[0]);
  assert.ok(isNear(await colour(), [16, 32, 48]), `the new picture is in front now: ${await colour()}`);
  assert.equal(await steps(), count + 1);
  await editor('performUndo');
  assert.ok(!isNear(await colour(), [16, 32, 48]), 'undo of the order');

  // The description, and the caption.
  await createNewDocument(page);
  await pastePicture(page, 200, 100);
  await openMenu(await middle());
  await chooseInMenu(page, names.description);
  await page.waitForSelector('.pp-desc-dialog textarea');
  await page.$eval('.pp-desc-dialog textarea', (area) => { area.value = ''; });
  await page.type('.pp-desc-dialog textarea', 'A plan of the house');
  await page.click('.pp-desc-dialog .dialog-btn-primary');
  await settle(page);
  const description = () => page.evaluate(() => {
    const c = window.__wasm.getPageControlLayout(0).controls.find((control) => control.type === 'image');
    return window.__wasm.getPictureProperties(c.secIdx, c.paraIdx, c.controlIdx).description;
  });
  assert.equal(await description(), 'A plan of the house');
  await editor('performUndo');
  assert.notEqual(await description(), 'A plan of the house');

  // Another file in the same frame.
  const folder = mkdtempSync(join(tmpdir(), 'rhwp-picture-'));
  try {
    const png = await page.evaluate(() => {
      const canvas = document.createElement('canvas');
      canvas.width = 100;
      canvas.height = 100;
      const g = canvas.getContext('2d');
      g.fillStyle = '#102030';
      g.fillRect(0, 0, 100, 100);
      return canvas.toDataURL('image/png').split(',')[1];
    });
    const file = join(folder, 'other.png');
    writeFileSync(file, Buffer.from(png, 'base64'));
    await openMenu(await middle());
    const [chooser] = await Promise.all([page.waitForFileChooser(), chooseInMenu(page, names.replace)]);
    count = await steps();
    await chooser.accept([file]);
    await page.waitForFunction((n) => window.__inputHandler.history.undoStack.length > n, {}, count);
    await settle(page);
    const replaced = (await pictures(page))[0];
    near(replaced.w, 100, 1, 'the new picture fits in the old frame, width');
    near(replaced.h, 100, 1, 'the new picture fits in the old frame, height');
    const point = await middle();
    assert.ok(isNear((await coloursAt(page, [point]))[0], [16, 32, 48]), 'the page shows the new file');

    // The browser gets the file of the picture as it is in the document.
    const saved = await page.evaluate(async (name) => {
      const files = [];
      const create = URL.createObjectURL;
      URL.createObjectURL = (blob) => { files.push(blob); return create.call(URL, blob); };
      const names = [];
      const click = HTMLAnchorElement.prototype.click;
      HTMLAnchorElement.prototype.click = function save() { names.push(this.download); };
      try {
        window.__savePicture = { files, names };
        const { x, y } = name;
        document.elementFromPoint(x, y).dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: x, clientY: y, button: 2 }));
        await new Promise((done) => setTimeout(done, 100));
        [...document.querySelectorAll('.context-menu .md-item')].find((row) => row.dataset.cmd === 'insert:picture-save').click();
        const bytes = new Uint8Array(await files[0].arrayBuffer());
        return { name: names[0], type: files[0].type, bytes: btoa(String.fromCharCode(...bytes)) };
      } finally {
        URL.createObjectURL = create;
        HTMLAnchorElement.prototype.click = click;
      }
    }, point);
    assert.deepEqual(saved, { name: 'other.png', type: 'image/png', bytes: png });
  } finally {
    rmSync(folder, { recursive: true });
  }

  await openMenu(await middle());
  count = await steps();
  await chooseInMenu(page, names.caption);
  const hasCaption = () => page.evaluate(() => {
    const c = window.__wasm.getPageControlLayout(0).controls.find((control) => control.type === 'image');
    return window.__wasm.getPictureProperties(c.secIdx, c.paraIdx, c.controlIdx).hasCaption;
  });
  assert.equal(await hasCaption(), true);
  assert.equal(await steps(), count + 1, 'one undo step for the caption');
  await page.keyboard.press('Escape');
  await editor('performUndo');
  assert.equal(await hasCaption(), false, 'undo of the caption');

  // A right click on the text beside the picture gives the menu of the text.
  await openMenu(await middle());
  await closeMenu();
  assert.equal(await isSelected(), true);
  const box = (await pictures(page))[0].screen;
  await openMenu({ x: box.x + box.w + 150, y: box.y + box.h - 5 });
  assert.equal(await isSelected(), false, 'the selection ends');
  assert.ok(!(await entries()).some((row) => row.name === names.crop), 'the menu of the text');

  // "Top and bottom" leaves no text below the picture, also for a picture in the middle of a paragraph.
  await createNewDocument(page);
  await typeText(page, 'some words of a long paragraph '.repeat(8));
  for (let i = 0; i < 100; i++) await page.keyboard.press('ArrowLeft');
  await pastePicture(page, 200, 60);
  await openMenu(await middle());
  await chooseInMenu(page, names.wrap, names.between);
  const covered = await page.evaluate(() => {
    const picture = window.__wasm.getPageControlLayout(0).controls.find((control) => control.type === 'image');
    return JSON.parse(window.__wasm.doc.getPageTextLayout(0)).runs.filter((run) => run.text.trim()
      && run.y < picture.y + picture.h - 1 && run.y + run.h > picture.y + 1
      && run.x < picture.x + picture.w - 1 && run.x + run.w > picture.x + 1).map((run) => run.text);
  });
  assert.deepEqual(covered, [], 'the picture covers no text');

  // Selected cells and a selected table keep their own menus, also above a picture.
  await createNewDocument(page);
  const table = await page.evaluate(() => {
    const made = window.__wasm.createTable(0, 0, 0, 2, 2);
    window.__inputHandler.eventBus.emit('document-changed');
    return made;
  });
  await settle(page);
  await clickCell(page, table, 0);
  await pastePicture(page, 80, 40);
  await page.keyboard.press('F5');
  assert.equal(await page.evaluate(() => window.__inputHandler.cursor.isInCellSelectionMode()), true);
  await openMenu(await middle());
  assert.equal(await isSelected(), false, 'the selected cells stay selected');
  assert.equal(await page.evaluate(() => window.__inputHandler.cursor.isInCellSelectionMode()), true);
  await closeMenu();
  await page.keyboard.press('Escape');
  await page.evaluate(({ paraIdx, controlIdx }) => {
    window.__inputHandler.cursor.enterTableObjectSelectionDirect(0, paraIdx, controlIdx);
  }, table);
  await openMenu(await middle());
  assert.equal(await isSelected(), false, 'the table stays selected');
  assert.equal(await page.evaluate(() => window.__inputHandler.cursor.isInTableObjectSelection()), true);
  await closeMenu();

  // A picture of the body is not a part of the header that the user edits.
  await createNewDocument(page);
  await pastePicture(page, 80, 40);
  await page.evaluate(() => {
    window.__wasm.createHeaderFooter(0, true, 0);
    window.__inputHandler.cursor.enterHeaderFooterMode(true, 0, 0, 0);
  });
  await openMenu(await middle());
  assert.equal(await isSelected(), false, 'a picture of the body in the mode of the header');
  console.log('PASS: the right-click menu of a picture');
});
