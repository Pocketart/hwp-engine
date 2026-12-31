/** Where a bookmark is, and what part of the text a new block bookmark holds. */
import { hyperlinkTarget } from './hyperlink.ts';
import type { BookmarkInfo, ControlPlace, DocumentPosition } from './types.ts';

export interface TextBlock {
  /** The first paragraph */
  place: ControlPlace;
  start: number;
  /** The last paragraph, in the same list of paragraphs */
  endPara: number;
  end: number;
}

/** Null for a selection that starts in one cell and ends in another one, and for an empty selection. */
export function selectedBlock(selection: { start: DocumentPosition; end: DocumentPosition } | null): TextBlock | null {
  if (!selection) return null;
  const [first, last] = [hyperlinkTarget(selection.start), hyperlinkTarget(selection.end)];
  const list = ({ section, para, cellPath }: ControlPlace): string => JSON.stringify(cellPath.length === 0
    ? [section] : [section, para, cellPath.slice(0, -1), cellPath[cellPath.length - 1].slice(0, 2)]);
  if (first.cellPath.length !== last.cellPath.length || list(first) !== list(last)) return null;
  const inList = ({ para, cellPath }: ControlPlace): number => cellPath.at(-1)?.[2] ?? para;
  const block = { place: first, start: selection.start.charOffset, endPara: inList(last), end: selection.end.charOffset };
  return block.endPara > inList(first) || (block.endPara === inList(first) && block.end > block.start) ? block : null;
}

/** The start and the end of a bookmark for the caret. A bookmark without a block has one place. Null in a header, a note or a caption. */
export function bookmarkRange(bookmark: BookmarkInfo): { start: DocumentPosition; end: DocumentPosition } | null {
  const { place, areas = [] } = bookmark;
  if (place.headerFooter || areas.some((area) => area !== 'table' && area !== 'textBox')) return null;
  const at = (inList: number, charOffset: number): DocumentPosition => {
    if (place.cellPath.length === 0) return { sectionIndex: place.section, paragraphIndex: inList, charOffset };
    const cellPath = place.cellPath.map(([controlIndex, cellIndex, cellParaIndex], index) => ({
      controlIndex, cellIndex, cellParaIndex: index === place.cellPath.length - 1 ? inList : cellParaIndex,
    }));
    return {
      sectionIndex: place.section, paragraphIndex: inList, charOffset, parentParaIndex: place.para,
      ...cellPath[0], cellPath, isTextBox: areas.at(-1) === 'textBox',
    };
  };
  const first = place.cellPath.at(-1)?.[2] ?? place.para;
  const start = at(first, bookmark.start);
  return { start, end: bookmark.kind === 'block' ? at(bookmark.endPara!, bookmark.end!) : start };
}
