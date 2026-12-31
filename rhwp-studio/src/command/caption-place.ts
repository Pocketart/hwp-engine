/** The caption of a table, a picture or a shape: eight places, or none. */
import type { CommandServices } from './types';
import type { CellPathEntry, DocumentPosition } from '@/core/types';
import type { WasmBridge } from '@/core/wasm-bridge';
import type { InputHandler } from '@/engine/input-handler';
import { getObjectProps, setObjectProps, type ObjectPropsRef } from '@/engine/object-props';

/** The numbers are those of a table. A picture and a shape use the names. */
export interface CaptionPlace { side: 0 | 1 | 2 | 3; align: 0 | 1 | 2 }

const SIDES = ['Left', 'Right', 'Top', 'Bottom'] as const;
const ALIGNS = ['Top', 'Center', 'Bottom'] as const;

/** The commands `insert:caption-*` and their places, in the order of the menu. */
export const CAPTION_PLACES = {
  top: { side: 2, align: 0 },
  lt: { side: 0, align: 0 },
  lm: { side: 0, align: 1 },
  lb: { side: 0, align: 2 },
  rt: { side: 1, align: 0 },
  rm: { side: 1, align: 1 },
  rb: { side: 1, align: 2 },
  bottom: { side: 3, align: 0 },
} as const satisfies Record<string, CaptionPlace>;

/** A new caption without another choice, as in Hancom's program: 30 mm wide, 3 mm from the object. */
const NEW_CAPTION = { captionWidth: Math.round(30 * 283.46), captionSpacing: Math.round(3 * 283.46) };
/** The number of the cell that means "the caption" for a table and a shape. In a picture, the caption is cell 0. */
const CAPTION_CELL = 65534;

export type CaptionPlaceName = keyof typeof CAPTION_PLACES;

/** The place of the caption in the properties of an object or a table. */
export function captionPlaceOf(props: { hasCaption?: boolean; captionDirection?: unknown; captionVertAlign?: unknown }): CaptionPlaceName | 'none' {
  if (!props.hasCaption) return 'none';
  const numberIn = (value: unknown, names: readonly string[]): number => (typeof value === 'number' ? value : names.indexOf(String(value)));
  const side = numberIn(props.captionDirection, SIDES);
  const align = numberIn(props.captionVertAlign, ALIGNS);
  // Above and below, the caption has the whole width, thus the alignment has no effect.
  const found = Object.entries(CAPTION_PLACES).find(([, place]) => place.side === side && (side >= 2 || place.align === align));
  return (found?.[0] ?? 'bottom') as CaptionPlaceName;
}

interface CaptionTarget {
  table: boolean;
  ref: ObjectPropsRef;
  /** The object is selected. Without it, the caret is in the object. */
  selected: boolean;
}

/** The selected object, or the object around the caret. A table in a cell of another table has no function for it. */
function captionTarget(ih: InputHandler, wasm: WasmBridge): CaptionTarget | null {
  const object = ih.getSelectedPictureRef();
  if (object) {
    if (ih.isMultiPictureSelection() || object.type === 'equation' || object.type === 'group') return null;
    return { table: false, ref: object as ObjectPropsRef, selected: true };
  }
  const nested = (path?: CellPathEntry[]): boolean => (path?.length ?? 0) > 1;
  const table = ih.getSelectedTableRef();
  if (table) {
    if (nested(table.cellPath)) return null;
    return { table: true, ref: { ...table, type: 'table', cellPath: undefined }, selected: true };
  }
  const pos = ih.getCursorPosition();
  if (pos.parentParaIndex === undefined || pos.controlIndex === undefined || nested(pos.cellPath)) return null;
  const ref = { sec: pos.sectionIndex, ppi: pos.parentParaIndex, ci: pos.controlIndex };
  if (!pos.isTextBox) return { table: true, ref: { ...ref, type: 'table' }, selected: false };
  for (const type of ['shape', 'image']) {
    try {
      if (getObjectProps(wasm, { ...ref, type })) return { table: false, ref: { ...ref, type }, selected: false };
    } catch { /* The control has another type. */ }
  }
  return null;
}

function hasCaption(wasm: WasmBridge, target: CaptionTarget): boolean {
  const { sec, ppi, ci } = target.ref;
  const props = target.table ? wasm.getTableProperties(sec, ppi, ci) : getObjectProps(wasm, target.ref);
  return !!props.hasCaption;
}

/**
 * Gives the object a caption, or moves its caption to `place`. The text of a caption stays.
 * The caret then stands at the end of the caption, so that a person can write at once.
 * Without `place`, a caption that exists stays where it is, and a new one stands below the object.
 */
export function putCaption(services: CommandServices, place?: CaptionPlace): void {
  const ih = services.getInputHandler();
  if (!ih) return;
  const target = captionTarget(ih, services.wasm);
  if (!target) return;
  const { sec, ppi, ci, cellPath } = target.ref;
  const exists = hasCaption(services.wasm, target);
  let end: number | undefined;
  if (!exists || place) {
    const { side, align } = place ?? CAPTION_PLACES.bottom;
    ih.executeOperation({
      kind: 'snapshot',
      operationType: exists ? 'moveCaption' : 'addCaption',
      operation: (wasm) => {
        const result = (target.table
          ? wasm.setTableProperties(sec, ppi, ci, { hasCaption: true, captionDirection: side, captionVertAlign: align })
          : setObjectProps(wasm, target.ref, {
            hasCaption: true, captionDirection: SIDES[side], captionVertAlign: ALIGNS[align],
            ...(exists ? {} : NEW_CAPTION),
          })) as { captionCharOffset?: number } | undefined;
        if (!exists) end = result?.captionCharOffset;
        return caretBeside(ih, target);
      },
    });
  }
  // The caption of an object in a cell has no place for the caret from here.
  if (cellPath?.length) return;
  const cell = target.ref.type === 'image' ? 0 : CAPTION_CELL;
  try { end ??= services.wasm.getCellParagraphLength(sec, ppi, ci, cell, 0); } catch { end = 0; }
  if (target.selected && target.table) ih.exitTableObjectSelection();
  else if (target.selected) ih.exitPictureObjectSelectionAndAfterEdit();
  if (cell === 0) ih.enterInlineEditing(sec, ppi, ci, end);
  else ih.enterTableCaptionEditing(sec, ppi, ci, end);
}

/** Removes the caption with its text. Undo brings both back. */
export function removeCaption(services: CommandServices): void {
  const ih = services.getInputHandler();
  if (!ih) return;
  const target = captionTarget(ih, services.wasm);
  if (!target || !hasCaption(services.wasm, target)) return;
  const { sec, ppi, ci } = target.ref;
  ih.executeOperation({
    kind: 'snapshot',
    operationType: 'removeCaption',
    operation: (wasm) => {
      if (target.table) wasm.setTableProperties(sec, ppi, ci, { hasCaption: false });
      else setObjectProps(wasm, target.ref, { hasCaption: false });
      return caretBeside(ih, target);
    },
  });
}

/** A place for the caret that stays valid when the caption comes and goes. */
function caretBeside(ih: InputHandler, target: CaptionTarget): DocumentPosition {
  const outside = ih.getPositionOutsideSelectedPicture();
  if (outside) return outside;
  const pos = ih.getCursorPosition();
  const inCaption = pos.cellIndex === CAPTION_CELL || (pos.isTextBox && target.ref.type === 'image');
  if (!target.selected && !inCaption) return pos;
  return { sectionIndex: target.ref.sec, paragraphIndex: target.ref.ppi, charOffset: 0 };
}
