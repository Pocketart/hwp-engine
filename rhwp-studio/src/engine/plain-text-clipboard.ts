/** Copy and paste of text without its format. */
import type { DocumentPosition } from '@/core/types';
import type { WasmBridge } from '@/core/wasm-bridge';
import { InsertTextCommand, SplitParagraphCommand, SplitParagraphInCellCommand, type EditContext } from './command';
import { tableObjectClipboardTarget } from './table-object-clipboard-target';
/* eslint-disable @typescript-eslint/no-explicit-any */

/** The engine gives these names as the text of an object that has no text. */
const OBJECT_NAMES = new Set(['[표]', '[그림]', '[도형]', '[컨트롤]']);

/** The lines of a text from any program. */
export function textLines(text: string): string[] {
  return text.split(/\r\n|\r|\n/);
}

/** The text of the clipboard. It is empty if the clipboard has only an object of this editor. */
export function textWithoutObjectName(wasm: WasmBridge, text: string): string {
  return OBJECT_NAMES.has(text) && wasm.clipboardHasControl() ? '' : text;
}

/** The text of the selection, also of a cell block and of a selected object. It is empty if there is none. */
export function readSelectedText(this: any): string {
  const wasm: WasmBridge = this.wasm;
  const picture = this.cursor.isInPictureObjectSelection() ? this.cursor.getSelectedPictureRef() : null;
  const table = this.cursor.isInTableObjectSelection() ? this.cursor.getSelectedTableRef() : null;
  if (picture) {
    wasm.copyControl(picture.sec, picture.ppi, picture.ci, picture.cellPath?.length ? JSON.stringify(picture.cellPath) : '');
  } else if (table) {
    const target = tableObjectClipboardTarget(table);
    wasm.copyControl(table.sec, table.ppi, target.controlIndex, target.ownerCellPathJson);
  } else {
    const clipboardData = new DataTransfer();
    const copied = this.onCopy({ clipboardData, preventDefault: () => {} });
    return copied ? clipboardData.getData('text/plain') : '';
  }
  return textWithoutObjectName(wasm, wasm.getClipboardText());
}

/** Puts only this text on the clipboard of the system. It must run in a click or in a press of a key. */
export function writePlainText(text: string): void {
  const write = (event: ClipboardEvent) => {
    event.preventDefault();
    event.stopImmediatePropagation();
    event.clipboardData?.setData('text/plain', text);
  };
  document.addEventListener('copy', write, true);
  try {
    document.execCommand('copy');
  } finally {
    document.removeEventListener('copy', write, true);
  }
}

/** Puts the text at the caret, with the format of the text there. It is one step of the history. */
export function pasteTextWithoutFormat(this: any, text: string, hasSelection: boolean): void {
  this.executeOperation({ kind: 'snapshot', operationType: 'pasteText', operation: (wasm: WasmBridge) => {
    if (hasSelection) this.deleteSelection({ deferRecord: true });
    let position: DocumentPosition = this.cursor.getPosition();
    const insert = () => {
      for (const [index, line] of textLines(text).entries()) {
        if (index > 0) {
          const inCell = position.parentParaIndex !== undefined;
          position = new (inCell ? SplitParagraphInCellCommand : SplitParagraphCommand)(position).execute(wasm);
        }
        if (line) position = new InsertTextCommand(position, line).execute(wasm);
      }
    };
    if (this.canBatchBodyPaste()) wasm.runInBatch(insert);
    else insert();
    return position;
  } });
}

/** Puts the text into the footnote that the user edits. The cursor of the body stays at its place. */
export function pasteTextInFootnote(this: any, text: string): void {
  const { cursor } = this;
  const target = {
    sectionIdx: cursor.fnSectionIdx as number, paraIdx: cursor.fnParaIdx as number,
    controlIdx: cursor.fnControlIdx as number, footnoteIndex: cursor.fnFootnoteIndex as number,
    pageNum: cursor.fnPageNum as number,
  };
  const { sectionIdx, paraIdx, controlIdx } = target;
  let innerParaIdx: number = cursor.fnInnerParaIdx;
  let charOffset: number = cursor.fnCharOffset;
  const context = (): EditContext => ({ mode: 'footnote', ...target, innerParaIdx, charOffset });
  const bodyPosition = cursor.getPosition();
  this.executeOperation({
    kind: 'snapshot',
    operationType: 'pasteTextInFootnote',
    editContext: context(),
    editContextAfter: context,
    operation: (wasm: WasmBridge) => {
      for (const [index, line] of textLines(text).entries()) {
        if (index > 0) {
          innerParaIdx = wasm.splitParagraphInFootnote(
            sectionIdx, paraIdx, controlIdx, innerParaIdx, charOffset,
          ).fnParaIndex;
          charOffset = 0;
        }
        if (line) {
          charOffset = wasm.insertTextInFootnote(
            sectionIdx, paraIdx, controlIdx, innerParaIdx, charOffset, line,
          ).charOffset;
        }
      }
      return { ...bodyPosition };
    },
  });
}
