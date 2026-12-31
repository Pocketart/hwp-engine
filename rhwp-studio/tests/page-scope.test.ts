/** The page setup of one section or of all sections (core/page-scope.ts), and the names of papers (core/paper.ts). */
import test from 'node:test';
import assert from 'node:assert/strict';
import '../src/i18n/index.ts';
import { planPageBorder, planPageDef, sectionsOf, type PageSetupTarget } from '../src/core/page-scope.ts';
import { hwpunitToMm, mmToHwpunit, PAPER_SIZES, paperOf } from '../src/core/paper.ts';
import type { PageBorderFillSettings, PageDef } from '../src/core/types.ts';

const a4 = (over: Partial<PageDef> = {}): PageDef => ({
  width: 59528, height: 84188, marginLeft: 8504, marginRight: 8504, marginTop: 5669, marginBottom: 4252,
  marginHeader: 4252, marginFooter: 4252, marginGutter: 0, landscape: false, binding: 0, ...over,
});

function documentOf(pages: PageDef[]) {
  const written: number[] = [];
  let batches = 0;
  const borders = pages.map((_, index) => ({ basis: index ? 'page' : 'paper', headerInside: false, fillType: 'none' }) as PageBorderFillSettings);
  const target: PageSetupTarget = {
    getSectionCount: () => pages.length,
    getPageDef: (section) => ({ ...pages[section] }),
    setPageDef: (section, def) => { written.push(section); pages[section] = def; },
    getPageBorderFill: (section) => ({ ...borders[section] }),
    setPageBorderFill: (section, settings) => { written.push(section); borders[section] = settings; },
    runInBatch: (work) => { batches += 1; return work(); },
  };
  return { target, pages, borders, written, batches: () => batches };
}

test('a change for the whole document keeps the other values of each section', () => {
  const { target, pages, written, batches } = documentOf([a4(), a4({ landscape: true, marginTop: 1000 }), a4({ marginLeft: 5000 })]);
  const change = planPageDef(target, sectionsOf(target, 0, 'document'), { marginLeft: 5000 });
  assert.deepEqual([change.refused, change.needed, written], [null, true, []], 'a plan changes nothing');
  change.apply();
  assert.deepEqual(written, [0, 1], 'the third section has the value already');
  assert.equal(batches(), 1, 'one layout for all sections');
  assert.deepEqual(pages, [a4({ marginLeft: 5000 }), a4({ marginLeft: 5000, landscape: true, marginTop: 1000 }), a4({ marginLeft: 5000 })]);
});

test('a change for one section leaves the others alone', () => {
  const { target, borders, written } = documentOf([a4(), a4()]);
  planPageBorder(target, sectionsOf(target, 1, 'section'), { headerInside: true }).apply();
  assert.deepEqual(written, [1]);
  assert.deepEqual(borders.map((one) => [one.basis, one.headerInside]), [['paper', false], ['page', true]]);
});

test('no section changes if one of them has no room for the text', () => {
  const { target, written } = documentOf([a4({ landscape: true }), a4()]);
  // 60 mm of text are left in the wide section, but nothing in the upright one.
  const change = planPageDef(target, sectionsOf(target, 0, 'document'), { marginLeft: mmToHwpunit(110), marginRight: mmToHwpunit(110) });
  assert.match(change.refused ?? '', /mm/);
  assert.equal(change.needed, false);
  change.apply();
  assert.deepEqual(written, []);
});

test('the same value again is no change', () => {
  const { target } = documentOf([a4()]);
  assert.equal(planPageDef(target, [0], { marginLeft: 8504 }).needed, false);
});

test('a paper has its name also on its side, and lengths keep one decimal', () => {
  assert.equal(paperOf({ width: 59528, height: 84188 })?.name, 'A4');
  assert.equal(paperOf({ width: 119055, height: 84188 })?.name, 'A3');
  // Files of Hancom's program have these sizes.
  assert.deepEqual([[51592, 72852], [72840, 103180], [59528, 84186], [84188, 119055], [61200, 79200]]
    .map(([width, height]) => paperOf({ width, height })?.name), ['B5', 'B4', 'A4', 'A3', 'Letter']);
  assert.equal(paperOf({ width: 59528, height: 80000 }), undefined);
  for (const { width, height, mm } of PAPER_SIZES) {
    assert.equal(mm, `${Math.round(hwpunitToMm(width))} × ${Math.round(hwpunitToMm(height))}`);
  }
  assert.equal(hwpunitToMm(mmToHwpunit(27.3)), 27.3);
});
