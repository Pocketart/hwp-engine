/** The credits are quiet, and they are there: a card at the status bar on hover, and plain text in the About window. */
import { runTest, assert } from './helpers.mjs';

const NOTICE = '본 제품은 한글과컴퓨터의 한글 문서 파일(.hwp) 공개 문서를 참고하여 개발하였습니다.';
const NAMES = ['Shaun "Hoseong" Cheon', 'Edward Kim', NOTICE];

/** The text of an element that a person can see, or an empty text. */
const seen = (page, selector) => page.evaluate((one) => {
  const element = document.querySelector(one);
  const box = element?.getBoundingClientRect();
  const inside = box && box.width > 0 && box.left >= 0 && box.top >= 0 && box.right <= innerWidth && box.bottom <= innerHeight;
  return inside && getComputedStyle(element).visibility === 'visible' ? element.innerText : '';
}, selector);

await runTest('The credits open on hover, and the About window shows them', async ({ page }) => {
  for (const [width, height] of [[1280, 900], [390, 844]]) {
    await page.setViewport({ width, height });
    await page.mouse.move(width / 2, height / 2);
    await page.waitForFunction(() => getComputedStyle(document.querySelector('.stb-credits-card')).visibility === 'hidden');

    await page.hover('#sb-credits');
    await page.waitForFunction(() => getComputedStyle(document.querySelector('.stb-credits-card')).opacity === '1');
    const card = await seen(page, '.stb-credits-card');
    for (const name of NAMES) assert(card.includes(name), `The card at ${width} px shows: ${name}`);

    await page.click('#sb-credits');
    await page.waitForSelector('.about-copyright');
    await page.$eval('.about-copyright', (element) => element.scrollIntoView());
    const about = await seen(page, '.about-copyright');
    for (const name of NAMES) assert(about.includes(name), `The About window at ${width} px shows: ${name}`);
    await page.keyboard.press('Escape');
    await page.waitForSelector('.about-copyright', { hidden: true });
  }
});
