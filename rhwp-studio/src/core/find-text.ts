/** All places of a text in the document, for the panel with the results. */
import type { WasmBridge } from './wasm-bridge';
import type { CellPathEntry, ControlPlace, DocumentPosition, SearchHit } from './types';
import { hyperlinkTarget } from './hyperlink.ts';

/** A place in a note, a header or a footer. The engine has another function for these. */
export interface NoteHit { area: 'footnote' | 'endnote' | 'header' | 'footer'; sec: number; para: number; cellPath: CellPathEntry[]; charOffset: number; length: number }
export type Hit = (SearchHit & { area?: undefined }) | NoteHit;
/** The options of `찾기`. The engine knows them under these names. */
export const FIND_OPTIONS = ['caseSensitive', 'wholeWord', 'severalWords', 'ignoreSpaces', 'wildcards'] as const;
export type FindOptions = Record<(typeof FIND_OPTIONS)[number], boolean>;
/** The last text to find. The window, the panel and the keys for the next result have it in common. */
export const lastFind = {
  query: '',
  /** `모두 찾기` of the window asks the panel for `query`, not for the selected text. */
  listAll: false,
  options: Object.fromEntries(FIND_OPTIONS.map((one) => [one, false])) as FindOptions,
};
/** The text around a result: before it, the result, and after it. */
export type Excerpt = [string, string, string];

const BEFORE = 24;
const AFTER = 60;

const pathOf = (hit: Hit): CellPathEntry[] | undefined => {
  if (hit.cellPath?.length) return hit.cellPath;
  const cell = hit.area ? undefined : hit.cellContext;
  return cell && [{ controlIndex: cell.ctrlIdx, cellIndex: cell.cellIdx, cellParaIndex: cell.cellPara }];
};

/** The paragraph of the caret, for `findNext`. In a caption, the search goes on from the paragraph of the object. */
export function placeOfCaret(caret: DocumentPosition): ControlPlace {
  try { return hyperlinkTarget(caret); } catch { return { section: caret.sectionIndex, para: caret.parentParaIndex ?? caret.paragraphIndex, cellPath: [] }; }
}

/** Are both results in the same paragraph? */
export const samePlace = (a: Hit, b: Hit): boolean => a.area === b.area && a.sec === b.sec && a.para === b.para && JSON.stringify(pathOf(a)) === JSON.stringify(pathOf(b));

/** The text of the paragraph from `start` on. An equation and a place that the engine cannot read have none. */
function textAt(wasm: WasmBridge, hit: Hit, start: number, count: number): string {
  if (!hit.area && hit.equationControl !== undefined) return '';
  const path = pathOf(hit);
  try {
    return path ? wasm.getTextInCellByPath(hit.sec, hit.para, JSON.stringify(path), start, count) : wasm.getTextRange(hit.sec, hit.para, start, count);
  } catch { return ''; }
}

export function excerptOf(wasm: WasmBridge, hit: Hit, query: string): Excerpt {
  const start = Math.max(0, hit.charOffset - BEFORE);
  const text = [...textAt(wasm, hit, start, hit.charOffset - start + hit.length + AFTER)];
  const at = hit.charOffset - start;
  if (text.length < at + hit.length) return ['', query, ''];
  return [(start > 0 ? '…' : '') + text.slice(0, at).join('').trimStart(), text.slice(at, at + hit.length).join(''), text.slice(at + hit.length).join('')];
}

/** The places in the text and in its tables come first, then those in notes, headers and footers. */
export const findAll = (wasm: WasmBridge, query: string, options: FindOptions): Hit[] => (query ? wasm.findAll(query, options) : []);

/** Can one place change alone? The engine changes notes and headers only all together. */
export const canReplaceOne = (hit: Hit): boolean => !hit.area && hit.equationControl === undefined;

export function replaceHit(wasm: WasmBridge, hit: Hit, text: string): void {
  const path = pathOf(hit);
  if (!path) { wasm.replaceText(hit.sec, hit.para, hit.charOffset, hit.length, text); return; }
  const place = JSON.stringify(path);
  // The new text comes first. Thus it gets the format of the old one, also at the start of a paragraph.
  if (text) wasm.insertTextInCellByPath(hit.sec, hit.para, place, hit.charOffset + hit.length, text);
  wasm.deleteTextInCellByPath(hit.sec, hit.para, place, hit.charOffset, hit.length);
}

/** Changes all places, and returns their number. */
export const replaceEach = (wasm: WasmBridge, query: string, text: string, options: FindOptions): number => wasm.replaceAllWithOptions(query, text, options);
