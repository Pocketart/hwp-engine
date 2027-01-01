/** 문서 끼워 넣기: the content of another file at the caret. */

/** The part of its format that the content keeps. Each one contains those before it. */
export const KEPT_FORMATS = ['letters', 'paragraphs', 'styles', 'pages'] as const;
/** `nothing`: the content takes the styles of this document, and keeps only what differs from its own styles. */
export type KeptFormat = 'nothing' | (typeof KEPT_FORMATS)[number];

/** `paraIdx` is the paragraph in the list of the place: the body text or the cell. This is the end of the new content. */
export type InsertedDocument =
  | { ok: true; section: number; paraIdx: number; charOffset: number }
  | { ok: false; problem: 'password' | 'protected' };
