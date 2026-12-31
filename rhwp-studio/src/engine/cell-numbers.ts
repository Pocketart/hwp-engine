import type { DocumentPosition } from '@/core/types';
import { withCellPathTarget } from './cell-block-format.ts';

export type NumberChange = 'separator-add' | 'separator-remove' | 'separator-toggle' | 'decimal-add' | 'decimal-remove';

/** One number, with an optional sign, currency and unit. A date or a sentence is not a number. */
const NUMBER = /^(\s*[(△▲▽▼]?\s*[+\-−]?\s*[₩￦$€£¥]?\s*[+\-−]?)(\d[\d,]*)(\.\d*)?\s*(?:%|원|천\s?원|만\s?원|백만\s?원|억\s?원)?\s*\)?\s*$/;

/** The place and the text of the change, or null if the text is not a number or stays the same. */
export function changeNumber(text: string, change: NumberChange): { at: number; remove: number; insert: string } | null {
  const [, before, whole, fraction = ''] = NUMBER.exec(text) ?? [];
  if (whole === undefined) return null;
  const digits = whole.replace(/,/g, '');
  const commas = change === 'separator-add' || (change !== 'separator-remove' && whole.includes(',') !== (change === 'separator-toggle'));
  let part = fraction;
  if (change === 'decimal-add') part = `${fraction || '.'}0`;
  if (change === 'decimal-remove') part = fraction.slice(0, -1).replace(/\.$/, '');
  const now = (commas ? digits.replace(/\B(?=(\d{3})+(?!\d))/g, ',') : digits) + part;
  if (now === whole + fraction) return null;
  // The first digit stays. Thus the new text gets the format of the number.
  return { at: before.length + 1, remove: whole.length + fraction.length - 1, insert: now.slice(1) };
}

/** Changes the numbers in the selected cells, or in the cell of the caret. All changes are one step of undo. */
export function changeCellNumbers(this: any, change: NumberChange): void {
  const at: DocumentPosition = this.cursor.getPosition();
  if (at.parentParaIndex === undefined || at.controlIndex === undefined || at.cellIndex === undefined) return;
  const block = this.getSelectedCellBlock();
  const sec: number = block?.sec ?? at.sectionIndex;
  const para: number = block?.ppi ?? at.parentParaIndex;
  const path = block?.cellPath ?? (block || !at.cellPath?.length
    ? [{ controlIndex: block?.ci ?? at.controlIndex, cellIndex: at.cellIndex, cellParaIndex: at.cellParaIndex ?? 0 }]
    : at.cellPath);
  const cells: number[] = block?.cellIndices ?? [path[path.length - 1].cellIndex];
  const edits = cells.flatMap((cell) => {
    const place = (cellPara: number) => JSON.stringify(withCellPathTarget(path, cell, cellPara));
    if (this.wasm.getCellPropertiesByPath(sec, para, place(0), cell).cellProtect) return [];
    return Array.from({ length: this.wasm.getCellParagraphCountByPath(sec, para, place(0)) }, (_, cellPara) => {
      const length = this.wasm.getCellParagraphLengthByPath(sec, para, place(cellPara));
      const edit = length > 0 ? changeNumber(this.wasm.getTextInCellByPath(sec, para, place(cellPara), 0, length), change) : null;
      return edit ? [{ ...edit, path: place(cellPara) }] : [];
    }).flat();
  });
  if (edits.length === 0) return;
  const selection = this.cursor.captureCellSelection();
  this.executeOperation({
    kind: 'snapshot',
    operationType: 'cellNumberFormat',
    operation: (wasm: any) => {
      for (const { path: cell, at: start, remove, insert } of edits) {
        if (insert) wasm.insertTextInCellByPath(sec, para, cell, start + remove, insert);
        if (remove) wasm.deleteTextInCellByPath(sec, para, cell, start, remove);
      }
      const here = edits.find((edit) => edit.path === JSON.stringify(withCellPathTarget(path, at.cellIndex!, at.cellParaIndex ?? 0)));
      return here && at.charOffset > here.at ? { ...at, charOffset: here.at + here.insert.length } : at;
    },
    selectionBefore: selection ? { mode: 'cellBlock', state: selection } : null,
  });
  if (block) this.updateCellSelection();
}
