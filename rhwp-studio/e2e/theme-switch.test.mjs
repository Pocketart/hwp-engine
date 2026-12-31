/**
 * The switch automatic / light / dark in the top bar.
 *
 * A user sees it at once, uses it with the mouse and with the keys, and the menu View > Theme shows the same choice.
 */
import { runTest, loadApp, createNewDocument, assert, screenshot } from './helpers.mjs';

const state = (page) => page.evaluate(() => {
  const choice = (selector) => [...document.querySelectorAll(selector)]
    .filter((item) => item.classList.contains('active')).map((item) => item.dataset.themeModeChoice).join();
  const buttons = [...document.querySelectorAll('#theme-switch button')];
  const shown = buttons.filter((button) => {
    const box = button.getBoundingClientRect();
    const at = document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2);
    return box.width >= 24 && box.height >= 24 && box.right <= innerWidth && button.contains(at);
  });
  return {
    mode: document.documentElement.dataset.themeMode,
    effective: document.documentElement.dataset.themeEffective,
    switch: choice('#theme-switch button'),
    menu: choice('.md-item[data-theme-mode-choice]'),
    checked: buttons.filter((button) => button.getAttribute('aria-checked') === 'true').length,
    tabStops: buttons.filter((button) => button.tabIndex === 0).length,
    names: buttons.every((button) => button.title.length > 0),
    shown: shown.map((button) => button.dataset.themeModeChoice).join(),
  };
});

const agrees = (now, mode) => now.mode === mode && now.switch === mode && now.menu === mode && now.checked === 1 && now.tabStops === 1;

runTest('Theme switch in the top bar', async ({ page }) => {
  await loadApp(page);
  await page.evaluate(() => { localStorage.removeItem('rhwp-settings'); window.__theme?.setThemeMode?.('system'); });
  await loadApp(page);
  await createNewDocument(page);

  let now = await state(page);
  assert(agrees(now, 'system'), `the first choice is automatic: ${JSON.stringify(now)}`);
  assert(now.shown === 'system,light,dark', `all three choices are on the screen without a click: ${now.shown}`);
  assert(now.names, 'each choice has a name');

  await page.click('#theme-switch [data-theme-mode-choice="dark"]');
  now = await state(page);
  assert(agrees(now, 'dark') && now.effective === 'dark', `a click takes the dark theme: ${JSON.stringify(now)}`);
  await screenshot(page, 'theme-switch-dark');

  await page.focus('#theme-switch .active');
  await page.keyboard.press('ArrowLeft');
  now = await state(page);
  assert(agrees(now, 'light') && now.effective === 'light', `an arrow key takes the choice beside it: ${JSON.stringify(now)}`);
  assert(await page.evaluate(() => document.activeElement?.dataset.themeModeChoice) === 'light', 'the focus follows the choice');

  await page.setViewport({ width: 400, height: 700 });
  now = await state(page);
  assert(now.shown === 'light', `a narrow window shows the current choice only: ${now.shown}`);
  await page.click('#theme-switch .active');
  now = await state(page);
  assert(agrees(now, 'dark') && now.shown === 'dark', `a click there takes the next choice: ${JSON.stringify(now)}`);

  await page.setViewport({ width: 1280, height: 900 });
  await loadApp(page);
  assert(agrees(await state(page), 'dark'), 'the choice stays after a reload');
  await page.evaluate(() => window.__theme?.setThemeMode?.('system'));
});
