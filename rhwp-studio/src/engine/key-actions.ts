import type { ControlLayoutItem } from '@/core/types';
import { selectPointerObjectFromHit, selectTableObject } from './input-handler-mouse';

/**
 * Deletes a word, the text of a line, or the text from the caret to the end of the line, as the keys of Hancom's program do.
 * On an empty line, the key for a line deletes the line itself.
 */
export function deletePart(this: any, part: 'word' | 'line' | 'line-end'): void {
  const { cursor } = this;
  if (cursor.hasSelection()) { this.deleteSelection(); return; }
  if (part === 'line') cursor.moveToLineStart();
  const start = cursor.getPosition();
  cursor.setAnchor();
  if (part === 'word') cursor.moveToWordBoundary(1);
  else cursor.moveToLineEnd();
  if (cursor.hasSelection()) { this.deleteSelection(); return; }
  cursor.clearSelection();
  if (part === 'line') this.handleDelete(start, cursor.isInCell());
}

/** F7 and F8 on selected cells: the selection grows to whole columns or whole rows. */
export function selectWholeCells(this: any, side: 'rows' | 'columns'): void {
  const range = this.cursor.getCellSelectionAnchorRange();
  if (!range) return;
  // The cursor keeps a place inside the table.
  const columns = side === 'columns';
  this.cursor.setCellSelectionAnchor(columns ? 0 : range.startRow, columns ? range.startCol : 0);
  this.cursor.setCellSelectionFocus(columns ? Infinity : range.endRow, columns ? range.endCol : Infinity);
  this.updateCellSelection();
}

/** Tab on a selected object: the next object of the text by page and by its order from back to front. After the last one comes the first one. */
export function selectNextObject(this: any, step: 1 | -1): void {
  const now = this.cursor.isInTableObjectSelection() ? this.cursor.getSelectedTableRef() : this.cursor.getSelectedPictureRef();
  if (!now || now.cellPath?.length || now.headerFooter || now.noteRef) return;
  // The engine counts the paragraphs of all sections in one row.
  const starts: number[] = [0];
  for (let section = 0; section < this.wasm.getSectionCount(); section++) starts.push(starts[section] + this.wasm.getParagraphCount(section));
  const objects = this.wasm.getObjectCycle().sort((a: any, b: any) => a.page - b.page || a.z - b.z || a.para - b.para || a.controlIndex - b.controlIndex);
  const at = objects.findIndex((one: any) => one.para === starts[now.sec] + now.ppi && one.controlIndex === now.ci);
  if (at < 0) return;
  for (let index = 1; index < objects.length; index++) {
    const next = objects[(at + step * index + index * objects.length) % objects.length];
    const sec = starts.findIndex((start) => next.para < start) - 1;
    const ppi = next.para - starts[sec];
    const control: ControlLayoutItem | undefined = this.wasm.getPageControlLayout(next.page).controls
      .find((one: ControlLayoutItem) => one.secIdx === sec && one.paraIdx === ppi && one.controlIdx === next.controlIndex && one.cellIdx === undefined && !one.headerFooter && !one.noteRef);
    if (!control) continue;
    const ref = { sec, ppi, ci: next.controlIndex, type: control.type, pageIndex: next.page };
    if (control.type === 'table') selectTableObject.call(this, ref);
    else selectPointerObjectFromHit.call(this, ref);
    this.scrollCaretIntoView({ pageIndex: next.page, x: control.x, y: control.y, height: control.h });
    return;
  }
}
