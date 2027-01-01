/** All places of a text in the document, for the panel with the results. */
import type { WasmBridge } from './wasm-bridge';
import type { CellPathEntry, SearchHit } from './types';

/** A place in a note, a header or a footer. The engine has another function for these. */
export interface NoteHit { area: 'footnote' | 'endnote' | 'header' | 'footer'; sec: number; para: number; cellPath: CellPathEntry[]; charOffset: number; length: number }
export type Hit = (SearchHit & { area?: undefined }) | NoteHit;
export interface FindOptions { caseSensitive: boolean; wholeWord: boolean }
/** The text around a result: before it, the result, and after it. */
export type Excerpt = [string, string, string];

const BEFORE = 24;
const AFTER = 60;
/** A letter of a word. In Korean, a particle belongs to the word: `문서` is no whole word in `문서를`. */
const WORD = /[\p{L}\p{N}_]/u;

const pathOf = (hit: Hit): CellPathEntry[] | undefined => {
  if (hit.cellPath?.length) return hit.cellPath;
  const cell = hit.area ? undefined : hit.cellContext;
  return cell && [{ controlIndex: cell.ctrlIdx, cellIndex: cell.cellIdx, cellParaIndex: cell.cellPara }];
};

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

/** Has the place no letter at both sides? */
function isWholeWord(wasm: WasmBridge, hit: Hit): boolean {
  const start = Math.max(0, hit.charOffset - 1);
  const text = [...textAt(wasm, hit, start, hit.charOffset - start + hit.length + 1)];
  const [before, after] = [hit.charOffset > 0 ? text[0] : '', text[hit.charOffset - start + hit.length] ?? ''];
  return !WORD.test(before) && !WORD.test(after);
}

/** The places in the text and in its tables come first, then those in notes, headers and footers. */
export function findAll(wasm: WasmBridge, query: string, { caseSensitive, wholeWord }: FindOptions): Hit[] {
  if (!query) return [];
  const hits: Hit[] = [...wasm.searchAllText(query, caseSensitive, true), ...wasm.searchNoteHeaderText(query, caseSensitive)];
  return wholeWord ? hits.filter((hit) => isWholeWord(wasm, hit)) : hits;
}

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

/** Changes all places, and returns their number. Whole words of notes and headers stay. */
export function replaceEach(wasm: WasmBridge, query: string, text: string, { caseSensitive, wholeWord }: FindOptions): number {
  if (!wholeWord) return (wasm.replaceAll(query, text, caseSensitive).count ?? 0) + (wasm.replaceAllInNotesHeaders(query, text, caseSensitive).count ?? 0);
  // From the last place to the first one, so that no change moves a place that is still to come.
  const hits = findAll(wasm, query, { caseSensitive, wholeWord }).filter(canReplaceOne).reverse();
  for (const hit of hits) replaceHit(wasm, hit, text);
  return hits.length;
}
