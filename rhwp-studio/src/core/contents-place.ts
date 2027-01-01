/** Is a place in a table of contents, and where is it after an update? */
import { hyperlinkTarget } from './hyperlink.ts';
import { movedPosition } from './kept-place.ts';
import type { TableOfContentsInfo, TableOfContentsResult } from './contents.ts';
import type { ControlPlace, DocumentPosition } from './types.ts';

/** The list of paragraphs that has the place, and the number of the paragraph in it. */
function inList({ section, para, cellPath }: ControlPlace): { list: string; index: number } {
  if (cellPath.length === 0) return { list: String(section), index: para };
  const [control, cell, index] = cellPath[cellPath.length - 1];
  return { list: JSON.stringify([section, para, cellPath.slice(0, -1), control, cell]), index };
}

const placeOf = (pos: DocumentPosition): ControlPlace | null => {
  try { return hyperlinkTarget(pos); } catch { return null; }
};

/** The table of contents with this caret, or undefined */
export function contentsAt<T extends Pick<TableOfContentsInfo, 'place' | 'endPara'>>(all: readonly T[], pos: DocumentPosition): T | undefined {
  const place = placeOf(pos);
  if (!place) return undefined;
  const { list, index } = inList(place);
  return all.find((one) => {
    const first = inList(one.place);
    return first.list === list && first.index <= index && index <= one.endPara;
  });
}

/** The caret after an update. In the table of contents it stays near its line, and below it, it stays in its text. */
export function afterUpdate(pos: DocumentPosition, before: Pick<TableOfContentsInfo, 'place' | 'endPara'>, endPara: number): DocumentPosition {
  const place = placeOf(pos);
  const by = endPara - before.endPara;
  if (!place || by === 0) return pos;
  const [now, first] = [inList(place), inList(before.place)];
  // A cell below the table of contents has its paragraph in the body text.
  const inBody = before.place.cellPath.length === 0 && place.section === before.place.section;
  if (place.cellPath.length && inBody) return place.para > before.endPara ? movedPosition(pos, by) : pos;
  if (now.list !== first.list || now.index < first.index) return pos;
  if (now.index > before.endPara) return place.cellPath.length ? movedInCell(pos, by) : movedPosition(pos, by);
  const to = Math.min(now.index, endPara);
  return to === now.index ? pos : { ...(place.cellPath.length ? movedInCell(pos, to - now.index) : movedPosition(pos, to - now.index)), charOffset: 0 };
}

function movedInCell(pos: DocumentPosition, by: number): DocumentPosition {
  const last = (pos.cellPath?.length ?? 0) - 1;
  return {
    ...pos, paragraphIndex: pos.paragraphIndex + by,
    ...(pos.cellParaIndex === undefined ? {} : { cellParaIndex: pos.cellParaIndex + by }),
    ...(pos.cellPath ? { cellPath: pos.cellPath.map((one, at) => (at === last ? { ...one, cellParaIndex: one.cellParaIndex + by } : one)) } : {}),
  };
}

/** What the updates of some tables of contents did together */
export interface ContentsChanges { added: number; changed: number; removed: number; skipped: string[]; refused: number }

export function sumOfUpdates(results: readonly TableOfContentsResult[]): ContentsChanges {
  const sum: ContentsChanges = { added: 0, changed: 0, removed: 0, skipped: [], refused: 0 };
  for (const one of results) {
    if (!one.ok) { sum.refused++; continue; }
    sum.added += one.added.length;
    sum.changed += one.changed;
    sum.removed += one.removed.length;
    sum.skipped.push(...one.skipped);
  }
  return sum;
}
