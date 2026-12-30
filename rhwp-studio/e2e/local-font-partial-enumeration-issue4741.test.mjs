#!/usr/bin/env node

/**
 * If Local Font Access leaves out an installed font, the editor finds it by its name and keeps its exact widths.
 *
 * The runner shows the font to Chrome, see test-fonts.mjs. Chrome on macOS finds no font by a Korean name, so this font
 * has one Latin name. In this page only, queryLocalFonts gives an incomplete list.
 */

import { assert, loadApp, runTest, setTestCase } from './helpers.mjs';

const FACE = 'Source Sans 3';
const TEST_TEXT = '로컬 글꼴 검사 Source Sans 0123456789 가나다라마';
const WIDTH_TOLERANCE_PX = 0.01;

runTest('Issue #4741 Local Font Access 부분 열거와 exact Canvas2D face', async ({ page }) => {
  await page.evaluateOnNewDocument(() => {
    Object.defineProperty(globalThis, 'queryLocalFonts', {
      configurable: true,
      value: async () => {
        globalThis.__issue4741QueryCount = (globalThis.__issue4741QueryCount ?? 0) + 1;
        return [{
          family: 'Issue4741 Enumerated Control',
          fullName: 'Issue4741 Enumerated Control Regular',
          postscriptName: 'Issue4741EnumeratedControl-Regular',
          style: 'Regular',
        }];
      },
    });
  });
  await loadApp(page);

  setTestCase('#4741 부분 열거 후보 probe와 patched/raw Canvas 폭');
  const result = await page.evaluate(async ({ face, text }) => {
    const localFonts = globalThis.__localFonts;
    if (!localFonts) throw new Error('개발용 local-font 진단 표면을 찾을 수 없습니다');
    const originalStoredSnapshot = localStorage.getItem('rhwp-local-fonts');
    await localFonts.clearStoredLocalFonts();

    const isolatedFrame = document.createElement('iframe');
    isolatedFrame.hidden = true;
    document.body.appendChild(isolatedFrame);
    const rawContext = isolatedFrame.contentDocument?.createElement('canvas').getContext('2d');
    if (!rawContext) throw new Error('격리된 raw Canvas2D context를 만들 수 없습니다');
    rawContext.font = `72px "${face}"`;
    const rawWidth = rawContext.measureText(text).width;
    const rawEffectiveFont = rawContext.font;

    const detected = await localFonts.detectLocalFonts({
      force: true,
      includeRegistered: true,
      candidateFamilies: [face, 'Issue4741 Missing Control'],
    });
    const state = localFonts.getLocalFontState();
    const record = localFonts.resolveLocalFont(face);

    const canvas = document.createElement('canvas');
    const context = canvas.getContext('2d');
    if (!context) throw new Error('patched Canvas2D context를 만들 수 없습니다');
    context.font = `72px "${face}"`;
    const patchedWidth = context.measureText(text).width;
    const patchedEffectiveFont = context.font;

    const queryCountAfterFirstDetection = globalThis.__issue4741QueryCount ?? 0;
    await localFonts.detectLocalFonts({ candidateFamilies: [face] });
    const queryCountAfterCachedDetection = globalThis.__issue4741QueryCount ?? 0;

    const result = {
      rawWidth,
      patchedWidth,
      widthDelta: Math.abs(rawWidth - patchedWidth),
      rawEffectiveFont,
      patchedEffectiveFont,
      detected,
      state,
      record,
      queryCountAfterFirstDetection,
      queryCountAfterCachedDetection,
    };
    if (originalStoredSnapshot === null) {
      localStorage.removeItem('rhwp-local-fonts');
    } else {
      localStorage.setItem('rhwp-local-fonts', originalStoredSnapshot);
    }
    return result;
  }, { face: FACE, text: TEST_TEXT });

  assert(result.queryCountAfterFirstDetection === 1, 'Local Font Access는 최초 감지에서 한 번만 호출');
  assert(result.queryCountAfterCachedDetection === 1, '같은 감지 세대의 후보는 cache에서 재사용');
  assert(result.detected.includes(FACE), '열거에서 빠진 exact face를 raw probe로 확인');
  assert(result.record?.detectionSource === 'font-presence-probe', 'probe-only provenance 보존');
  assert(result.state.probedFamilies.includes(FACE), 'snapshot에 probe-positive 후보 기록');
  assert(result.state.unresolvedFamilies.includes('Issue4741 Missing Control'), '음성 후보도 확인 완료로 기록');
  assert(result.patchedEffectiveFont.includes(FACE), 'patched Canvas가 exact face를 보존');
  assert(!/GulimChe|monospace/u.test(result.patchedEffectiveFont), '고정폭이 아닌 글꼴을 고정폭 fallback으로 분류하지 않음');
  assert(
    result.widthDelta <= WIDTH_TOLERANCE_PX,
    `patched/raw Canvas 폭 일치: delta=${result.widthDelta}px`,
  );

  console.log(JSON.stringify(result, null, 2));


}, { skipLoadApp: true });
