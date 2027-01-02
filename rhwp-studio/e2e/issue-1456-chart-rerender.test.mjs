/**
 * A chart is visible although the browser loads its picture after the first paint (#1456).
 *
 * The editor paints a chart or an OLE object as a picture, and the browser loads this picture later. The first paint shows
 * an empty place. The page paints again when the picture is loaded, also if it has no other picture.
 *
 * Case A: a document with a chart has colored pixels.
 * Case B: another chart in the same session looks different, so the page does not show the pixels of the first one.
 * Case C: `refreshPages()` without a new document keeps the chart visible.
 *
 * To run it alone:
 *   cd rhwp-studio
 *   npx vite --host 127.0.0.1 --port 7700 &
 *   # macOS: CHROME_PATH 지정 필요
 *   CHROME_PATH="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" \
 *     node e2e/issue-1456-chart-rerender.test.mjs --mode=headless
 */
import { PNG } from 'pngjs';
import {
  runTest,
  loadHwpFile,
  captureCanvasScreenshot,
  assert,
  setTestCase,
} from './helpers.mjs';

const CHART_A = 'chart/세로막대형/묶은세로막대형.hwp';
const CHART_B = 'chart/원형/2차원원형.hwp';
const OUT_DIR = '../output/e2e/issue-1456';

/** The page shows the loaded pictures after 1,500 ms at the latest. */
async function waitReRender(page, ms = 2200) {
  await page.evaluate((d) => new Promise((r) => setTimeout(r, d)), ms);
}

/** 유채색(채도 충분) 픽셀 비율 — 차트의 막대/라인/조각 색 검출. 흑백 텍스트·백지 배경 제외 */
function coloredPixelRatio(buffer) {
  const png = PNG.sync.read(buffer);
  const total = png.width * png.height;
  if (total === 0) return 0;
  let colored = 0;
  for (let i = 0; i < png.data.length; i += 4) {
    const r = png.data[i];
    const g = png.data[i + 1];
    const b = png.data[i + 2];
    const a = png.data[i + 3];
    if (a < 16) continue; // 투명 배경
    const max = Math.max(r, g, b);
    const min = Math.min(r, g, b);
    if (max - min > 40 && max > 40) colored += 1; // 채도 + 비백 → 유채색
  }
  return colored / total;
}

/** 두 캔버스 PNG 의 픽셀 차이 비율(크기 다르면 명백히 다름=1) */
function pixelDiffRatio(bufA, bufB) {
  const a = PNG.sync.read(bufA);
  const b = PNG.sync.read(bufB);
  if (a.width !== b.width || a.height !== b.height) return 1;
  const total = a.width * a.height;
  if (total === 0) return 0;
  let diff = 0;
  for (let i = 0; i < a.data.length; i += 4) {
    const d =
      Math.abs(a.data[i] - b.data[i]) +
      Math.abs(a.data[i + 1] - b.data[i + 1]) +
      Math.abs(a.data[i + 2] - b.data[i + 2]);
    if (d > 30) diff += 1;
  }
  return diff / total;
}

runTest('#1456 차트/OLE rawSvg 첫 로드 재렌더', async ({ page }) => {
  // ── 케이스 A: 새 세션 차트 HWP 첫 로드 → 비공백 ──────────────
  setTestCase('A: 차트 HWP 첫 로드 비공백');
  const a = await loadHwpFile(page, CHART_A);
  assert(a.pageCount >= 1, `차트 A 로드(pageCount=${a.pageCount})`);
  await waitReRender(page);
  const { buffer: bufA } = await captureCanvasScreenshot(page, `${OUT_DIR}/chartA.png`, 'chart A');
  const ratioA = coloredPixelRatio(bufA);
  assert(ratioA > 0.003, `차트 A 유채색 픽셀 ${(ratioA * 100).toFixed(3)}% > 0.3% (비공백 렌더)`);

  // ── 케이스 B: 같은 세션 다른 차트 교체 로드 → 비재사용 ───────
  setTestCase('B: 다른 차트 비재사용(고착 검증)');
  const b = await loadHwpFile(page, CHART_B);
  assert(b.pageCount >= 1, `차트 B 로드(pageCount=${b.pageCount})`);
  await waitReRender(page);
  const { buffer: bufB } = await captureCanvasScreenshot(page, `${OUT_DIR}/chartB.png`, 'chart B');
  const ratioB = coloredPixelRatio(bufB);
  assert(ratioB > 0.003, `차트 B 유채색 픽셀 ${(ratioB * 100).toFixed(3)}% > 0.3% (비공백 렌더)`);

  const diff = pixelDiffRatio(bufA, bufB);
  assert(diff > 0.02, `차트 B↔A 픽셀 차이 ${(diff * 100).toFixed(2)}% > 2% (B가 A 캐시 미재사용)`);

  // ── 케이스 C: 같은 문서 refresh → 비공백 ────────────────────
  setTestCase('C: 같은 차트 refreshPages 비공백');
  await page.evaluate(() => window.__canvasView.refreshPages());
  await page.waitForSelector('#scroll-container canvas', { timeout: 10000 });
  await waitReRender(page);
  const { buffer: bufC } = await captureCanvasScreenshot(page, `${OUT_DIR}/chartB-refresh.png`, 'chart B refresh');
  const ratioC = coloredPixelRatio(bufC);
  assert(ratioC > 0.003, `차트 B refresh 유채색 픽셀 ${(ratioC * 100).toFixed(3)}% > 0.3% (동일 문서 비공백)`);
});
