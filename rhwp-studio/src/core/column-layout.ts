/** The sizes of the columns of a page, as Hancom's program changes them. All sizes are HWPUNIT. */
export interface Column { width: number; gap: number }

/** The value of `getColumnDef` in the engine. */
export interface ColumnLayout {
  columnCount: number;
  /** 0: one column after the other, 1: columns of the same height, 2: parallel columns */
  columnType: number;
  sameWidth: boolean;
  spacing: number;
  /** 0: from the left, 1: from the right, 2: from the inner side of two pages */
  direction: number;
  /** The width of the text of the page. */
  bodyWidth: number;
  /** The width of each column, and the gap after it. The last gap is 0. */
  columns: Column[];
  /** 0: no line between the columns. The other numbers are those of the lines of a table. */
  separatorType: number;
  separatorWidth: number;
  separatorColor: string;
}

export const COLUMN_PRESETS = ['one', 'two', 'three', 'left', 'right'] as const;
export type ColumnPreset = typeof COLUMN_PRESETS[number];

/** 8 mm */
export const COLUMN_GAP = 2268;
/** 10 mm. Hancom's program permits no smaller column. */
export const LEAST_COLUMN = 2835;

const between = (value: number, least: number, most: number): number => Math.max(least, Math.min(most, value));

export const mostColumns = (bodyWidth: number): number => Math.max(1, Math.floor(bodyWidth / LEAST_COLUMN));

/** Columns of the same width. If the gap is too large, it becomes smaller. */
export function evenColumns(count: number, gap: number, bodyWidth: number): Column[] {
  if (count < 2) return [{ width: bodyWidth, gap: 0 }];
  const most = Math.max(0, Math.floor((bodyWidth - count * LEAST_COLUMN) / (count - 1)));
  const space = between(gap, 0, most);
  const width = Math.floor((bodyWidth - space * (count - 1)) / count);
  return Array.from({ length: count }, (_, index) => ({ width, gap: index === count - 1 ? 0 : space }));
}

/** `left` has a narrow column at the left, and `right` has it at the right. The other column is two times as wide. */
export function presetColumns(preset: ColumnPreset, bodyWidth: number): { columns: Column[]; sameWidth: boolean } {
  if (preset !== 'left' && preset !== 'right') {
    return { columns: evenColumns({ one: 1, two: 2, three: 3 }[preset], COLUMN_GAP, bodyWidth), sameWidth: true };
  }
  const text = bodyWidth - COLUMN_GAP;
  const narrow = Math.round(text / 3);
  const widths = preset === 'left' ? [narrow, text - narrow] : [text - narrow, narrow];
  return { columns: [{ width: widths[0], gap: COLUMN_GAP }, { width: widths[1], gap: 0 }], sameWidth: false };
}

/** The preset that has these columns, or null. */
export function presetOf(layout: Pick<ColumnLayout, 'columnCount' | 'sameWidth' | 'columns'>): ColumnPreset | null {
  const { columnCount: count, columns } = layout;
  if (count <= 1) return 'one';
  if (layout.sameWidth) return count === 2 ? 'two' : count === 3 ? 'three' : null;
  if (count !== 2 || columns.length !== 2) return null;
  const share = columns[0].width / (columns[0].width + columns[1].width);
  if (Math.abs(share - 1 / 3) < 0.01) return 'left';
  return Math.abs(share - 2 / 3) < 0.01 ? 'right' : null;
}

/** The column takes its new width from the next one, and the last column from the one before. The gaps stay. */
export function withWidth(columns: readonly Column[], index: number, width: number): Column[] {
  const next = columns.map((column) => ({ ...column }));
  if (next.length < 2) return next;
  const other = index === next.length - 1 ? index - 1 : index + 1;
  const both = next[index].width + next[other].width;
  next[index].width = between(width, LEAST_COLUMN, both - LEAST_COLUMN);
  next[other].width = both - next[index].width;
  return next;
}

/** The gap takes its new size from the column after it. */
export function withGap(columns: readonly Column[], index: number, gap: number): Column[] {
  const next = columns.map((column) => ({ ...column }));
  if (index >= next.length - 1) return next;
  const both = next[index].gap + next[index + 1].width;
  next[index].gap = between(gap, 0, both - LEAST_COLUMN);
  next[index + 1].width = both - next[index].gap;
  return next;
}

/** All columns get `width`, and the gaps take the rest. */
export function withSameWidth(count: number, width: number, bodyWidth: number): Column[] {
  if (count < 2) return evenColumns(1, 0, bodyWidth);
  const own = between(width, LEAST_COLUMN, Math.floor(bodyWidth / count));
  return evenColumns(count, Math.round((bodyWidth - own * count) / (count - 1)), bodyWidth);
}
