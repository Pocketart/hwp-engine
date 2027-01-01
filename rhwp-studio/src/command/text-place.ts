/** The caret or a short selection as a place in the text, for the functions that put a control there. */
import type { CommandServices } from './types';
import type { DocumentPosition, TextPlace } from '@/core/types';
import type { WasmBridge } from '@/core/wasm-bridge';
import { hyperlinkRange, hyperlinkTarget } from '@/core/hyperlink';
import { keepPlaces, movedPosition } from '@/core/kept-place';

export interface TextRange {
  /** Where the caret or the selection starts. */
  start: DocumentPosition;
  place: TextPlace;
  /** The selected text, or an empty text. */
  text: string;
  /** Removes the selected text. Call it in the operation that puts something else there. `after` letters are new before it. */
  remove(wasm: WasmBridge, after?: number): void;
}

const readText = (wasm: WasmBridge, at: TextPlace, count: number): string => (at.path
  ? wasm.getTextInCellByPath(at.section, at.para, at.path, at.offset, count)
  : wasm.getTextRange(at.section, at.para, at.offset, count));

function selectedRange(services: CommandServices): ReturnType<typeof hyperlinkRange> | null {
  const ih = services.getInputHandler();
  if (!ih?.canEditHyperlink()) return null;
  try {
    return hyperlinkRange(ih.getCursorPosition(), ih.hasSelection() ? structuredClone(ih.getSelection()) : null);
  } catch {
    return null;
  }
}

/** Null in a header, a footer or a note, for a selected object, and for a selection of more than one paragraph. */
export function textRange(services: CommandServices): TextRange | null {
  const range = selectedRange(services);
  return range && rangeAt(services, range);
}

/** For a dialog: call the result just before the change. It is null if an edit changed the paragraph. */
export function keptTextRange(services: CommandServices): (() => TextRange | null) | null {
  const range = selectedRange(services);
  if (!range) return null;
  const find = keepPlaces(services.wasm, [range.target]);
  return () => {
    const by = find();
    return by === null ? null : rangeAt(services, { ...range, target: { ...range.target, para: range.target.para + by }, pos: movedPosition(range.pos, by) });
  };
}

/** The caret, for a dialog that puts something there without a look at the selection. The result is null if an edit changed the paragraph. */
export function keptCaret(services: CommandServices): (() => DocumentPosition | null) | null {
  const ih = services.getInputHandler();
  if (!ih?.canEditHyperlink()) return null;
  const pos = structuredClone(ih.getCursorPosition());
  const find = keepPlaces(services.wasm, [hyperlinkTarget(pos)]);
  return () => {
    const by = find();
    return by === null ? null : movedPosition(pos, by);
  };
}

function rangeAt(services: CommandServices, range: ReturnType<typeof hyperlinkRange>): TextRange {
  const { section, para, cellPath } = range.target;
  const path = cellPath.length
    ? JSON.stringify(cellPath.map(([controlIndex, cellIndex, cellParaIndex]) => ({ controlIndex, cellIndex, cellParaIndex })))
    : undefined;
  const count = range.end - range.start;
  const place = { section, para, path, offset: services.wasm.textOffsetAtCaret(section, para, range.start, path) };
  return {
    start: range.pos,
    place,
    text: count ? readText(services.wasm, place, services.wasm.textOffsetAtCaret(section, para, range.end, path) - place.offset) : '',
    remove: (wasm, after = 0) => {
      if (!count) return;
      if (path) wasm.deleteTextInCellByPath(section, para, path, range.start + after, count, true);
      else wasm.deleteRange(section, para, range.start + after, para, range.end + after, true);
    },
  };
}
