/** Three ways to paste: keep the format, take the format of the place, or only the text. And seven ways for copied cells. */
import { CELLS_PLACES, type CellsPlace } from '@/core/cell-paste';
import type { DocumentPosition } from '@/core/types';
import type { WasmBridge } from '@/core/wasm-bridge';
/* eslint-disable @typescript-eslint/no-explicit-any */

/** Copied cells in a cell: beside it, over the cells from there, or as a table in the cell. */
export type CellPasteMode = CellsPlace | 'nested';
export type PasteMode = 'keep' | 'match' | 'plain' | CellPasteMode;

const CELL_MODES: ReadonlySet<string> = new Set([...CELLS_PLACES, 'nested']);
export const isCellPaste = (mode: PasteMode): mode is CellPasteMode => CELL_MODES.has(mode);

/** Selected cells of a table: the first one, the one at the lower right corner, and all. */
export interface ChosenCells { first: number; last: number; all: number[] }

/** The style, the paragraph and the letters at the caret, as numbers of the document. */
export interface PlaceFormat { style: number; para: number; letters: number }

/** What a paste put into the document. With it, a person can choose another way after the paste. */
export interface PasteSource {
  data: DataTransfer;
  at: DocumentPosition;
  /** The text that the paste replaced. */
  replaced: { start: DocumentPosition; end: DocumentPosition } | null;
  /** The selected cells that took copied cells. */
  cells?: ChosenCells | null;
  /** The paste in the list of the undo steps. After another edit, the last step is another one. */
  step?: unknown;
}

const TYPES = ['text/plain', 'text/html', 'text/rtf'];

/** The browser empties the clipboard of an event after the event. A copy stays. */
export function copyClipboard(from: DataTransfer): DataTransfer {
  const copy = new DataTransfer();
  for (const type of TYPES) {
    const text = from.getData(type);
    if (text) copy.setData(type, text);
  }
  for (const file of from.files ?? []) copy.items.add(file);
  return copy;
}

export function readPlaceFormat(this: any): PlaceFormat | null {
  const at: DocumentPosition = this.cursor.getSelectionOrdered?.()?.start ?? this.cursor.getPosition();
  const { style, para } = paragraphs(this.wasm, at).read(paragraphOf(at));
  const letters: number | undefined = this.getCharProperties().charShapeId;
  return para === undefined || letters === undefined ? null : { style, para, letters };
}

const paragraphOf = (at: DocumentPosition): number => (at.parentParaIndex === undefined ? at.paragraphIndex : at.cellParaIndex ?? 0);

/** The paragraphs of the body, or those of the cell of `at`. */
function paragraphs(wasm: WasmBridge, at: DocumentPosition) {
  const sec = at.sectionIndex;
  const outer = at.parentParaIndex;
  if (outer === undefined) {
    return {
      offset: (_: number, caret: number) => caret,
      length: (para: number) => wasm.getParagraphLength(sec, para),
      read: (para: number) => ({ style: wasm.getStyleAt(sec, para).id, para: wasm.getParaPropertiesAt(sec, para).paraShapeId }),
      style: (para: number, id: number) => { wasm.applyStyle(sec, para, id); },
      shape: (para: number, id: number) => { wasm.setParaShapeId(sec, para, id); },
      runs: (para: number, from: number, to: number) => wasm.getCharShapeRuns(sec, para, from, to),
      setRuns: (para: number, from: number, to: number, runs: ReturnType<WasmBridge['getCharShapeRuns']>) => { wasm.setCharShapeRuns(sec, para, from, to, runs); },
    };
  }
  const path = at.cellPath?.length ? at.cellPath : [{ controlIndex: at.controlIndex!, cellIndex: at.cellIndex!, cellParaIndex: 0 }];
  const place = (para: number) => JSON.stringify([...path.slice(0, -1), { ...path[path.length - 1], cellParaIndex: para }]);
  return {
    offset: (para: number, caret: number) => wasm.textOffsetAtCaret(sec, outer, caret, place(para)),
    length: (para: number) => wasm.getCellParagraphLengthByPath(sec, outer, place(para)),
    read: (para: number) => ({ style: wasm.getCellStyleAtByPath(sec, outer, place(para)).id, para: wasm.getCellParaPropertiesAtByPath(sec, outer, place(para)).paraShapeId }),
    style: (para: number, id: number) => { wasm.applyCellStyleByPath(sec, outer, place(para), id); },
    shape: (para: number, id: number) => { wasm.setCellParaShapeIdByPath(sec, outer, place(para), id); },
    runs: (para: number, from: number, to: number) => wasm.getCharShapeRunsInCellByPath(sec, outer, place(para), from, to),
    setRuns: (para: number, from: number, to: number, runs: ReturnType<WasmBridge['getCharShapeRuns']>) => { wasm.setCharShapeRunsInCellByPath(sec, outer, place(para), from, to, runs); },
  };
}

/**
 * Gives the pasted text from `start` to `end` the format of the place. A table and a picture in it keep their own look.
 * It runs inside the snapshot of the paste, so that both are one step of undo.
 */
export function takePlaceFormat(wasm: WasmBridge, start: DocumentPosition, end: DocumentPosition, format: PlaceFormat): void {
  const body = paragraphs(wasm, start);
  const [first, last] = [paragraphOf(start), paragraphOf(end)];
  wasm.runInBatch(() => {
    for (let para = first; para <= last; para++) {
      const length = body.length(para);
      const from = para === first ? Math.min(body.offset(para, start.charOffset), length) : 0;
      const to = para === last ? Math.min(body.offset(para, end.charOffset), length) : length;
      // The text after the caret was there before. A new style must not change its letters.
      const after = to < length ? body.runs(para, to, length) : [];
      const now = body.read(para);
      if (now.style !== format.style) body.style(para, format.style);
      if (body.read(para).para !== format.para) body.shape(para, format.para);
      if (to > from) body.setRuns(para, from, to, [{ startOffset: from, endOffset: to, charShapeId: format.letters }]);
      if (after.length > 0 && now.style !== format.style) body.setRuns(para, to, length, after);
    }
  });
}

/** Takes back the last paste, and pastes the same content in another way. */
export function repaste(this: any, mode: PasteMode): void {
  const source: PasteSource | null = this.pasteSource;
  if (!source || this.history.peekUndoTop() !== source.step) return;
  this.performUndo();
  this.cursor.clearSelection();
  this.cursor.moveTo(source.replaced?.start ?? source.at);
  if (source.replaced) {
    this.cursor.setAnchor();
    this.cursor.moveTo(source.replaced.end);
  }
  this.pasteIntoCells = source.cells ?? null;
  this.pasteNow(new ClipboardEvent('paste', { clipboardData: source.data, cancelable: true }), mode);
}
