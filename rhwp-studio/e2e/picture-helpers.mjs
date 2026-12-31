/** Helpers for the browser tests that paste a picture and drag it with the real mouse. */

/** Waits until the editor drew the last change. */
export const settle = (page) => page.evaluate(() => new Promise((done) => {
  requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(done, 60)));
}));

/**
 * Pastes a picture with four quarters: red, green, blue and yellow, from the left and from the top.
 * The paste is a real clipboard event with a PNG file, as a user makes it.
 */
export async function pastePicture(page, width, height) {
  const before = await page.evaluate(async (w, h) => {
    const canvas = document.createElement('canvas');
    canvas.width = w;
    canvas.height = h;
    const g = canvas.getContext('2d');
    ['#e00000', '#00a000', '#0000e0', '#e0c000'].forEach((colour, i) => {
      g.fillStyle = colour;
      g.fillRect((i % 2) * w / 2, Math.floor(i / 2) * h / 2, w / 2, h / 2);
    });
    const blob = await new Promise((done) => canvas.toBlob(done, 'image/png'));
    const files = new DataTransfer();
    files.items.add(new File([blob], 'picture.png', { type: 'image/png' }));
    const ih = window.__inputHandler;
    const count = window.__wasm.getPageControlLayout(0).controls.filter((c) => c.type === 'image').length;
    ih.textarea.focus();
    ih.textarea.dispatchEvent(new ClipboardEvent('paste', { clipboardData: files, bubbles: true, cancelable: true }));
    return count;
  }, width, height);
  await page.waitForFunction((count) => window.__wasm.getPageControlLayout(0).controls
    .filter((c) => c.type === 'image').length > count, {}, before);
  await settle(page);
}

/** Takes the first picture out of the text and puts it at a place of the page, in HWPUNIT from the edges of the paper. */
export async function floatPicture(page, horzOffset, vertOffset) {
  await page.evaluate((x, y) => {
    const c = window.__wasm.getPageControlLayout(0).controls.find((control) => control.type === 'image');
    window.__wasm.setPictureProperties(c.secIdx, c.paraIdx, c.controlIdx, {
      treatAsChar: false, textWrap: 'InFrontOfText',
      horzRelTo: 'Paper', horzAlign: 'Left', horzOffset: x, vertRelTo: 'Paper', vertAlign: 'Top', vertOffset: y,
    });
    window.__inputHandler.eventBus.emit('document-changed');
  }, horzOffset, vertOffset);
  await settle(page);
}

/** Saves the document and opens the saved file, as `Hwp` or as `Hwpx`. */
export async function reopen(page, format) {
  await page.evaluate(async (name) => {
    const wasm = window.__wasm;
    wasm.loadDocument(wasm[`export${name}`](), `saved.${name.toLowerCase()}`);
    await window.__canvasView.loadDocument();
  }, format);
  await settle(page);
}

/** The pictures of a page, with their box in pixels of the window. */
export const pictures = (page, pageIndex = 0) => page.evaluate((index) => {
  const ih = window.__inputHandler;
  const content = document.querySelector('#scroll-content');
  const rect = content.getBoundingClientRect();
  const zoom = ih.viewportManager.getZoom();
  const left = rect.left + ih.virtualScroll.getPageLeftResolved(index, content.clientWidth);
  const top = rect.top + ih.virtualScroll.getPageOffset(index);
  return window.__wasm.getPageControlLayout(index).controls.filter((c) => c.type === 'image').map((c) => ({
    ...c, screen: { x: left + c.x * zoom, y: top + c.y * zoom, w: c.w * zoom, h: c.h * zoom },
  }));
}, pageIndex);

/** A point of a page, given in pixels of the page, in pixels of the window. */
export const pointOnPage = (page, x, y, pageIndex = 0) => page.evaluate((px, py, index) => {
  const ih = window.__inputHandler;
  const content = document.querySelector('#scroll-content');
  const rect = content.getBoundingClientRect();
  const zoom = ih.viewportManager.getZoom();
  return {
    x: rect.left + ih.virtualScroll.getPageLeftResolved(index, content.clientWidth) + px * zoom,
    y: rect.top + ih.virtualScroll.getPageOffset(index) + py * zoom,
  };
}, x, y, pageIndex);

/** The cells of a table of the body in the order of the file, with their boxes in pixels of the page. */
export const cellsOf = (page, table) => page.evaluate(({ paraIdx, controlIdx, path }) => (path
  ? window.__wasm.getTableCellBboxesByPath(0, paraIdx, JSON.stringify(path))
  : window.__wasm.getTableCellBboxes(0, paraIdx, controlIdx)), table);

/** Clicks in a cell, near its lower left corner, where no picture is. */
export async function clickCell(page, table, index, button = 'left') {
  const box = (await cellsOf(page, table)).find((cell) => cell.cellIdx === index);
  const point = await pointOnPage(page, box.x + 6, box.y + box.h - 6);
  await page.mouse.click(point.x, point.y, { button });
  await settle(page);
}

/** Clicks an entry of the context menu. The names before the last one are submenus. */
export async function chooseInMenu(page, ...names) {
  for (const [level, name] of names.entries()) {
    const row = await page.evaluateHandle((label) => [...document.querySelectorAll('.context-menu .md-item, .context-menu .md-sub')]
      .find((entry) => entry.firstChild.textContent.trim() === label && entry.getClientRects().length), name);
    if (!row.asElement()) throw new Error(`The context menu has no entry ${name}`);
    if (level === names.length - 1) await row.asElement().click();
    else await row.asElement().hover();
  }
  await settle(page);
}

/** Selects a picture with a click in its middle. */
export async function selectPicture(page, index = 0, pageIndex = 0) {
  const { screen } = (await pictures(page, pageIndex))[index];
  await page.mouse.click(screen.x + screen.w / 2, screen.y + screen.h / 2);
  await settle(page);
}

/** The place of a handle of the selected object, in pixels of the window. */
export const handleAt = (page, dir) => page.evaluate((name) => {
  const rect = document.querySelector('#scroll-content').getBoundingClientRect();
  const handle = window.__inputHandler.pictureObjectRenderer.handles.find((h) => h.dir === name);
  if (!handle) throw new Error(`The handle ${name} is missing`);
  return { x: rect.left + handle.cx, y: rect.top + handle.cy };
}, dir);

/** The stored values of a picture, also if undo ended its selection. */
export const pictureProps = (page, index = 0, pageIndex = 0) => page.evaluate((n, pageNumber) => {
  const c = window.__wasm.getPageControlLayout(pageNumber).controls.filter((control) => control.type === 'image')[n];
  const p = window.__inputHandler.getObjectProperties({
    sec: c.secIdx, ppi: c.paraIdx, ci: c.controlIdx, type: 'image', cellPath: c.cellPath, headerFooter: c.headerFooter,
  });
  return Object.fromEntries(['width', 'height', 'horzOffset', 'vertOffset', 'treatAsChar', 'cropLeft', 'cropTop',
    'cropRight', 'cropBottom', 'originalWidth', 'originalHeight', 'rotationAngle'].map((key) => [key, p[key]]));
}, index, pageIndex);

/** The colours that the user sees at these points of the window, as `[red, green, blue]`. */
export async function coloursAt(page, points) {
  const shot = await page.screenshot({ encoding: 'base64' });
  return page.evaluate(async (data, places) => {
    const image = await createImageBitmap(await (await fetch(`data:image/png;base64,${data}`)).blob());
    const canvas = document.createElement('canvas');
    canvas.width = image.width;
    canvas.height = image.height;
    const g = canvas.getContext('2d', { willReadFrequently: true });
    g.drawImage(image, 0, 0);
    const scale = image.width / window.innerWidth;
    return places.map(({ x, y }) => [...g.getImageData(Math.round(x * scale), Math.round(y * scale), 1, 1).data].slice(0, 3));
  }, shot, points);
}

/** Drags from one point to another one. `during` runs before the mouse button goes up. */
export async function drag(page, from, to, during) {
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(to.x, to.y, { steps: 5 });
  await settle(page);
  await during?.();
  await page.mouse.up();
  await settle(page);
}
