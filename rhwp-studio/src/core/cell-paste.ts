/** 셀 붙이기: where copied cells go in another table. The cell with the caret is the place. */

/** `over` takes the format and the text of the cells, and `contents` only the text. */
export const CELLS_PLACES = ['left', 'right', 'above', 'below', 'over', 'contents'] as const;
export type CellsPlace = (typeof CELLS_PLACES)[number];

/**
 * `cell` is the first pasted cell. `outside` is the number of copied cells without a place in the table. With a `problem`, nothing
 * changed: the border for the new cells goes through a merged cell, or the table would be too large.
 */
export type PastedCells =
  | { ok: true; cell: number; block: [number, number, number, number]; outside: number }
  | { ok: false; problem: 'merged' | 'size' };
