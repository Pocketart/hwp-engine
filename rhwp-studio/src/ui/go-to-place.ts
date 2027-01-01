/** Goes to a place in the document, for example to a heading, or to the target of a link. */
import type { InputHandler } from '@/engine/input-handler';
import type { ReferenceParagraph } from '@/core/references';
import type { WasmBridge } from '@/core/wasm-bridge';
import type { DocumentPosition } from '@/core/types';
import { navigateToSearchHit } from './find-dialog';

/** The space above the place, so that a person also sees what is before it. */
const ABOVE = 48;
const CAPTION = 65534;

/** Puts the caret at the place, and the place at the top of the window. A note or a header has no such caret. Then the paragraph with the note, or the first page with the header, comes to the top. */
export function goToPlace(ih: InputHandler, wasm: WasmBridge, place: ReferenceParagraph, offset = 0): void {
  const { section, para, cellPath, headerFooter } = place;
  const inBody = (at: number, charOffset: number): void => navigateToSearchHit(ih, { found: true, sec: section, para: at, charOffset, length: 0 });
  if (headerFooter) inBody(0, 0);
  else if (cellPath.length === 0) inBody(para, offset);
  else {
    const path = cellPath.map(([controlIndex, cellIndex, cellParaIndex]) => ({ controlIndex, cellIndex, cellParaIndex }));
    if (isCell(wasm, place, path, offset)) navigateToSearchHit(ih, { found: true, sec: section, para, charOffset: offset, length: 0, cellPath: path });
    else inBody(para, 0);
  }
  const container = document.getElementById('scroll-container')!;
  const caret = container.querySelector('.caret');
  if (caret) container.scrollTop += caret.getBoundingClientRect().top - container.getBoundingClientRect().top - ABOVE;
  ih.focus();
}

function isCell(wasm: WasmBridge, { section, para, cellPath }: ReferenceParagraph, path: NonNullable<DocumentPosition['cellPath']>, offset: number): boolean {
  if (cellPath.some(([, cell]) => cell === CAPTION)) return false;
  try { return !!wasm.getCursorRectByPath(section, para, JSON.stringify(path), offset); } catch { return false; }
}
