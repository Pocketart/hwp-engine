/** The comparison and the history show the names and the values of a change in the language of the interface. */
import './support/korean-system.ts';
import assert from 'node:assert/strict';
import test from 'node:test';

import {
  changedCellLines, diffItemHtml, formatValue, kindLabel, NO_VALUE, objectLines, parseCells, previewText,
} from '../src/compare/diff-text.ts';
import { formatDiffLocationCombined, isComparePreviewAbsent } from '../src/compare/diff-location-label.ts';
import type { DiffItem } from '../src/compare/types.ts';
import { loadCatalog } from '../src/i18n/index.ts';
import { setLocale } from '../src/i18n/core.ts';

await loadCatalog('en');
await loadCatalog('de');

const item = (values: Partial<DiffItem>): DiffItem => ({
  id: '1', kind: 'table', severity: 'modified', path: { section: 0, paragraph: 2 }, title: 'title',
  leftPreview: '', rightPreview: '', ...values,
});

test('values without a text have a word of the language, and the stored word stays', () => {
  assert.equal(NO_VALUE, '(없음)', 'stored snapshots contain this word');
  assert.equal(previewText(''), '(없음)');
  setLocale('en');
  try {
    assert.equal(previewText(NO_VALUE), '(none)');
    assert.equal(formatValue('box', NO_VALUE), '(none)');
    assert.equal(formatValue('box', '120x-4'), '120px × -4px');
    assert.equal(formatValue('crop', '1,2,3,4'), 'left 1, top 2, right 3, bottom 4');
    assert.equal(formatValue('bc', '10/-5'), 'brightness 10, contrast -5');
    assert.equal(formatValue('flip', '01'), 'vertical');
    assert.equal(kindLabel('paragraphMeta'), 'Paragraph');
    assert.equal(isComparePreviewAbsent(` ${NO_VALUE} `), true);
  } finally {
    setLocale('ko');
  }
});

test('the changes of a table name the cells, in the order of the table', () => {
  setLocale('en');
  try {
    const left = 'r=2 c=2 cprev="r2c1=old&r1c2=same" csha="r2c1=a&r1c2=b"';
    const right = 'r=2 c=2 cprev="r2c1=new%20text&r1c2=same&r1c1=added" csha="r2c1=c&r1c2=b&r1c1=d"';
    assert.deepEqual(changedCellLines(left, right), {
      left: 'Row 1, column 1: (none)\nRow 2, column 1: old',
      right: 'Row 1, column 1: added\nRow 2, column 1: new text',
    });
    const html = diffItemHtml(item({ leftPreview: left, rightPreview: right }), 'Section 1');
    assert.match(html, /\[Table\] title/);
    assert.match(html, /Text in the cell: Row 2, column 1: old → new text/);
    assert.doesNotMatch(html, /csha|[가-힣]/);
    assert.deepEqual(objectLines(right, 2), [
      'Row 2, column 1: new text', 'Row 1, column 2: same', '... more cells: 1', 'Rows: 2', 'Columns: 2',
    ]);
  } finally {
    setLocale('ko');
  }
});

test('a text of the document cannot become HTML', () => {
  const html = diffItemHtml(item({ kind: 'text', leftPreview: '<img src=x>', rightPreview: 'a & b' }), null);
  assert.match(html, /&lt;img src=x&gt;/);
  assert.match(html, /a &amp; b/);
});

test('snapshots of an old version have other separators', () => {
  assert.deepEqual([...parseCells('r1c1:a;r1c2:b')], [['r1c1', 'a'], ['r1c2', 'b']]);
  assert.deepEqual([...parseCells('r1c1=100%&amp;r1c2=')], [['r1c1', '100%'], ['r1c2', '']]);
});

test('a place counts from 1 on both sides', () => {
  const place = item({ leftSectionPage: 3, rightSectionPage: 4 });
  assert.equal(formatDiffLocationCombined(place), '왼쪽: 1구역 3쪽 / 오른쪽: 1구역 4쪽');
  setLocale('de');
  try {
    assert.doesNotMatch(formatDiffLocationCombined(place) ?? '', /[가-힣{}]/);
  } finally {
    setLocale('ko');
  }
});
