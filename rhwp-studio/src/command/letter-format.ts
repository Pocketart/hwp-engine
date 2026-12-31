/** Clear the format of letters, and move a paragraph in or out. Both are tools of the toolbar and items of the menu Format. */
import type { CharProperties, DocumentPosition, ParaProperties } from '@/core/types';
import type { WasmBridge } from '@/core/wasm-bridge';
import type { InputHandler } from '@/engine/input-handler';
import { paragraphLengthFromPt } from '../core/paragraph-spacing.ts';
import type { CommandServices } from './types';

/** One step of the left margin: two letters of the default size. */
export const INDENT_STEP_PT = 20;
const LAST_LEVEL = 6;

/** The left margin after one step. A margin between two steps goes to the next one. */
export function nextIndentPt(nowPt: number, direction: 1 | -1): number {
  const now = Math.max(0, nowPt) / INDENT_STEP_PT;
  const step = direction > 0 ? Math.floor(now + 0.05) + 1 : Math.ceil(now - 0.05) - 1;
  return Math.max(0, step * INDENT_STEP_PT);
}

/** Each paragraph from `start` to `end`, with the letters that the range has in it. */
function paragraphsOf(wasm: WasmBridge, start: DocumentPosition, end: DocumentPosition): { at: DocumentPosition; from: number; to: number }[] {
  if (start.parentParaIndex !== undefined) {
    const first = start.cellParaIndex ?? 0;
    const last = end.cellIndex === start.cellIndex ? end.cellParaIndex ?? first : first;
    return Array.from({ length: last - first + 1 }, (_, index) => {
      const path = start.cellPath?.map((entry, depth, all) => depth === all.length - 1 ? { ...entry, cellParaIndex: first + index } : entry);
      const at = { ...start, cellParaIndex: first + index, cellPath: path };
      return { at, from: index === 0 ? start.charOffset : 0, to: first + index === last ? end.charOffset : lengthOf(wasm, at) };
    });
  }
  const found = [];
  for (let section = start.sectionIndex; section <= end.sectionIndex; section++) {
    const first = section === start.sectionIndex ? start.paragraphIndex : 0;
    const last = section === end.sectionIndex ? end.paragraphIndex : wasm.getParagraphCount(section) - 1;
    for (let paragraph = first; paragraph <= last; paragraph++) {
      const at = { sectionIndex: section, paragraphIndex: paragraph, charOffset: 0 };
      const isStart = section === start.sectionIndex && paragraph === start.paragraphIndex;
      const isEnd = section === end.sectionIndex && paragraph === end.paragraphIndex;
      found.push({ at, from: isStart ? start.charOffset : 0, to: isEnd ? end.charOffset : lengthOf(wasm, at) });
    }
  }
  return found;
}

const isDeep = (at: DocumentPosition) => (at.cellPath?.length ?? 0) > 1;

function lengthOf(wasm: WasmBridge, at: DocumentPosition): number {
  if (at.parentParaIndex === undefined) return wasm.getParagraphLength(at.sectionIndex, at.paragraphIndex);
  return isDeep(at)
    ? wasm.getCellParagraphLengthByPath(at.sectionIndex, at.parentParaIndex, JSON.stringify(at.cellPath))
    : wasm.getCellParagraphLength(at.sectionIndex, at.parentParaIndex, at.controlIndex!, at.cellIndex!, at.cellParaIndex!);
}

function styleOf(wasm: WasmBridge, at: DocumentPosition): number {
  if (at.parentParaIndex === undefined) return wasm.getStyleAt(at.sectionIndex, at.paragraphIndex).id;
  return (isDeep(at)
    ? wasm.getCellStyleAtByPath(at.sectionIndex, at.parentParaIndex, JSON.stringify(at.cellPath))
    : wasm.getCellStyleAt(at.sectionIndex, at.parentParaIndex, at.controlIndex!, at.cellIndex!, at.cellParaIndex!)).id;
}

function applyLetters(wasm: WasmBridge, at: DocumentPosition, from: number, to: number, props: string): void {
  if (at.parentParaIndex === undefined) wasm.applyCharFormat(at.sectionIndex, at.paragraphIndex, from, to, props);
  else if (isDeep(at)) wasm.applyCharFormatInCellByPath(at.sectionIndex, at.parentParaIndex, JSON.stringify(at.cellPath), from, to, props);
  else wasm.applyCharFormatInCell(at.sectionIndex, at.parentParaIndex, at.controlIndex!, at.cellIndex!, at.cellParaIndex!, from, to, props);
}

/** The letter shape of a style, as values for the engine. */
function lettersOfStyle(wasm: WasmBridge, style: number): Partial<CharProperties> {
  const {
    fontSize, bold, italic, underline, strikethrough, textColor, shadeColor, emboss, engrave, underlineType, underlineColor,
    outlineType, shadowType, shadowColor, shadowOffsetX, shadowOffsetY, strikeColor, subscript, superscript, ratios, spacings,
    relativeSizes, charOffsets, emphasisDot, underlineShape, strikeShape, kerning, fontFamilies, fontFamily,
  } = wasm.getStyleDetail(style).charProps;
  const fontSlotIds = wasm.resolveFontSlotIds(Array.from({ length: 7 }, (_, slot) => fontFamilies?.[slot] ?? fontFamily ?? null));
  return {
    fontSize, bold, italic, underline, strikethrough, textColor, shadeColor, emboss, engrave, underlineType, underlineColor,
    outlineType, shadowType, shadowColor, shadowOffsetX, shadowOffsetY, strikeColor, subscript, superscript, ratios, spacings,
    relativeSizes, charOffsets, emphasisDot, underlineShape, strikeShape, kerning, ...(fontSlotIds ? { fontSlotIds } : {}),
  };
}

/** The selected letters, or all letters of the paragraph, get the letter shape of their style again. */
export function clearLetterFormat({ wasm, eventBus }: CommandServices, ih: InputHandler): void {
  if (ih.isInCellSelectionMode()) {
    eventBus.emit('format-char', lettersOfStyle(wasm, styleOf(wasm, ih.getCursorPosition())));
    return;
  }
  const at = ih.getCursorPosition();
  const range = ih.getSelection() ?? { start: { ...at, charOffset: 0 }, end: { ...at, charOffset: lengthOf(wasm, at) } };
  const parts = paragraphsOf(wasm, range.start, range.end).filter((part) => part.to > part.from)
    .map((part) => ({ ...part, style: styleOf(wasm, part.at) }));
  if (parts.length === 0) return;
  const styles = [...new Set(parts.map((part) => part.style))];
  if (styles.length === 1) {
    ih.applyCharPropsToRange(range.start, range.end, lettersOfStyle(wasm, styles[0]));
    return;
  }
  ih.executeOperation({
    kind: 'snapshot',
    operationType: 'clearLetterFormat',
    operation: (wasm: WasmBridge) => {
      const letters = new Map(styles.map((style) => [style, JSON.stringify(lettersOfStyle(wasm, style))]));
      wasm.runInBatch(() => { for (const part of parts) applyLetters(wasm, part.at, part.from, part.to, letters.get(part.style)!); });
      return at;
    },
  });
}

const marginPt = (props: ParaProperties) => (props.marginLeftPx ?? props.marginLeft ?? 0) * 0.75;

/** A list or an outline changes its level. All other paragraphs change their left margin. */
export function changeIndent({ wasm }: CommandServices, ih: InputHandler, direction: 1 | -1): void {
  const props = ih.getParaProperties('spacing');
  const level = props.paraLevel ?? 0;
  if (props.headType === 'Outline' || props.headType === 'Number') {
    if (props.headType === 'Outline') {
      ih.changeOutlineLevel(direction);
      if ((ih.getParaProperties().paraLevel ?? 0) !== level) return;
    }
    const next = Math.min(LAST_LEVEL, Math.max(0, level + direction));
    if (next !== level) ih.applyParaPropsAtCursor({ paraLevel: next });
    return;
  }

  // Paragraphs of the text with different margins keep their difference.
  const range = ih.getSelection();
  if (range && range.start.parentParaIndex === undefined && !ih.isInCellSelectionMode()) {
    const parts = paragraphsOf(wasm, range.start, range.end)
      .map(({ at }) => ({ at, now: marginPt(wasm.getParaPropertiesAt(at.sectionIndex, at.paragraphIndex, 'spacing')) }));
    if (new Set(parts.map((part) => part.now)).size > 1) {
      const back = ih.getCursorPosition();
      ih.executeOperation({
        kind: 'snapshot',
        operationType: 'changeIndent',
        operation: (wasm: WasmBridge) => {
          wasm.runInBatch(() => {
            for (const { at, now } of parts) {
              wasm.applyParaFormat(at.sectionIndex, at.paragraphIndex, JSON.stringify({ marginLeft: paragraphLengthFromPt(nextIndentPt(now, direction)) }));
            }
          });
          return back;
        },
      });
      return;
    }
  }
  const now = marginPt(props);
  const next = nextIndentPt(now, direction);
  if (next !== now) ih.applyParaPropsAtCursor({ marginLeft: paragraphLengthFromPt(next) });
}
