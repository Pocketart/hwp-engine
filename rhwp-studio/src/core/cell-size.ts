/** The size of cells by whole columns and rows, so that the lines of a table stay straight. */
export interface CellBox { row: number; col: number; rowSpan: number; colSpan: number; width: number; height: number }
export interface CellSizeUpdate { cellIdx: number; widthDelta?: number; heightDelta?: number }

/** The changes for all cells, if each chosen cell gets this width or height in units of HWP. The index is the number of a cell. */
export function cellSizeUpdates(cells: readonly CellBox[], chosen: readonly number[], size: { width?: number; height?: number }): CellSizeUpdate[] {
  const changes = (wanted: number | undefined, lengthOf: (cell: CellBox) => number, first: (cell: CellBox) => number, spanOf: (cell: CellBox) => number): number[] => {
    if (wanted === undefined) return cells.map(() => 0);
    const tracks = new Map<number, number>();
    // A merged cell changes its last column, but only if no single cell changes one of its columns.
    for (const cell of chosen.map((index) => cells[index]).sort((a, b) => spanOf(a) - spanOf(b))) {
      const own = Array.from({ length: spanOf(cell) }, (_, index) => first(cell) + index);
      if (!own.some((track) => tracks.has(track))) tracks.set(own[own.length - 1], wanted - lengthOf(cell));
    }
    return cells.map((cell) => {
      if (spanOf(cell) === 1) return tracks.has(first(cell)) && chosen.some((index) => spanOf(cells[index]) === 1 && first(cells[index]) === first(cell))
        ? wanted - lengthOf(cell) : tracks.get(first(cell)) ?? 0;
      let delta = 0;
      for (let track = first(cell); track < first(cell) + spanOf(cell); track++) delta += tracks.get(track) ?? 0;
      return delta;
    });
  };
  const widths = changes(size.width, (cell) => cell.width, (cell) => cell.col, (cell) => cell.colSpan);
  const heights = changes(size.height, (cell) => cell.height, (cell) => cell.row, (cell) => cell.rowSpan);
  return cells.flatMap((_, cellIdx) => (widths[cellIdx] || heights[cellIdx]
    ? [{ cellIdx, ...(widths[cellIdx] ? { widthDelta: widths[cellIdx] } : {}), ...(heights[cellIdx] ? { heightDelta: heights[cellIdx] } : {}) }] : []));
}
