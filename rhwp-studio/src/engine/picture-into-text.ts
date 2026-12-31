/**
 * Puts a picture into the text at the caret: in the body, in a table cell or in a text box.
 *
 * The picture is one large letter there. It moves with the text, and the row of the table gets higher.
 */
import type { CellPathEntry, DocumentPosition } from '@/core/types';
import type { WasmBridge } from '@/core/wasm-bridge';
import { cellPathForEdit } from './command';

export interface NewPicture {
  data: Uint8Array;
  ext: string;
  /** The size of the file in pixels. The engine makes the picture smaller if the line has no room for it. */
  naturalWidth: number;
  naturalHeight: number;
  description?: string;
}

/** The paragraph that holds the text, and the way from it to the cell of the caret. */
function placeOf(at: DocumentPosition): [para: number, path: CellPathEntry[]] {
  return at.parentParaIndex === undefined
    ? [at.paragraphIndex, []]
    : [at.parentParaIndex, cellPathForEdit(at)];
}

/** The place in the same paragraph with another caret. */
const withCaret = ({ cursorRect: _, ...at }: DocumentPosition, charOffset: number): DocumentPosition =>
  ({ ...at, charOffset });

/** Puts a new picture at the caret and gives the place after it. */
export function insertPictureInText(wasm: WasmBridge, at: DocumentPosition, picture: NewPicture): DocumentPosition {
  const [para, path] = placeOf(at);
  const { logicalOffset } = wasm.insertInlinePicture(
    at.sectionIndex, para, path, at.charOffset, picture.data,
    picture.naturalWidth, picture.naturalHeight, picture.ext, picture.description ?? '',
  );
  return withCaret(at, logicalOffset);
}

/**
 * Puts the picture that the user copied in this document at the caret and gives the place after it. The result is
 * `null` if something else was copied, or if the picture floats and the caret is in the body.
 */
export function pasteCopiedPictureInText(wasm: WasmBridge, at: DocumentPosition): DocumentPosition | null {
  const [para, path] = placeOf(at);
  const { logicalOffset } = wasm.pastePictureInText(at.sectionIndex, para, path, at.charOffset);
  return logicalOffset === undefined ? null : withCaret(at, logicalOffset);
}
