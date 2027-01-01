import test from 'node:test';
import assert from 'node:assert/strict';
import { COLUMN_GAP, evenColumns, LEAST_COLUMN, presetColumns, presetOf, withGap, withSameWidth, withWidth, type Column } from '../src/core/column-layout.ts';
import { columnCommand } from '../src/command/columns.ts';

/** A4 with the margins of a new document */
const BODY = 42520;
const total = (columns: readonly Column[]): number => columns.reduce((sum, { width, gap }) => sum + width + gap, 0);
const widths = (columns: readonly Column[]): number[] => columns.map(({ width }) => width);

test('each choice gives columns that fill the width of the text, and the toolbar finds the choice again', () => {
  for (const [preset, count, command] of [['one', 1, 'page:col-1'], ['two', 2, 'page:col-2'], ['three', 3, 'page:col-3'], ['left', 2, 'page:col-left'], ['right', 2, 'page:col-right']] as const) {
    const { columns, sameWidth } = presetColumns(preset, BODY);
    assert.equal(columns.length, count);
    assert.ok(BODY - total(columns) >= 0 && BODY - total(columns) < count, `${preset}: ${total(columns)}`);
    const layout = { columnCount: count, sameWidth, columns };
    assert.equal(presetOf(layout), preset);
    assert.equal(columnCommand(layout), command);
  }
  assert.equal(presetOf({ columnCount: 4, sameWidth: true, columns: evenColumns(4, COLUMN_GAP, BODY) }), null);
});

test('the narrow column is at the left or at the right, and has half of the width of the other one', () => {
  const [left, right] = [presetColumns('left', BODY).columns, presetColumns('right', BODY).columns];
  assert.ok(Math.abs(left[1].width - 2 * left[0].width) <= 2);
  assert.deepEqual(widths(right), widths(left).reverse());
  assert.equal(left[0].gap, COLUMN_GAP);
});

test('with different widths, a column takes its width from the next one and the gaps stay', () => {
  const columns = evenColumns(3, COLUMN_GAP, BODY);
  const wide = withWidth(columns, 0, columns[0].width + 1000);
  assert.deepEqual(widths(wide), [columns[0].width + 1000, columns[1].width - 1000, columns[2].width]);
  const last = withWidth(columns, 2, columns[2].width + 500);
  assert.deepEqual(widths(last), [columns[0].width, columns[1].width - 500, columns[2].width + 500]);
  for (const changed of [wide, last]) assert.equal(total(changed), total(columns));
  assert.equal(withWidth(columns, 0, 1_000_000)[1].width, LEAST_COLUMN, 'no column is less than 10 mm wide');
  const gap = withGap(columns, 1, 5000);
  assert.deepEqual([gap[1].gap, total(gap)], [5000, total(columns)]);
});

test('with the same width, the gaps take the rest', () => {
  const columns = withSameWidth(2, 15000, BODY);
  assert.deepEqual(widths(columns), [15000, 15000]);
  assert.equal(columns[0].gap, BODY - 30000);
  assert.equal(evenColumns(2, 1_000_000, BODY)[0].width, LEAST_COLUMN);
});
