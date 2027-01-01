/** Cross references. */
import type { ControlPlace } from './types';

export type ReferenceKind = 'heading' | 'table' | 'picture' | 'equation' | 'footnote' | 'endnote' | 'bookmark';
/** The page number, the number (or the name of a bookmark), the text, or "above" and "below". */
export type ReferenceContent = 'page' | 'number' | 'text' | 'position';

/** An address of a paragraph. `headerFooter` is there for headers, footers and master pages, as for bookmarks. */
export type ReferenceParagraph = ControlPlace & { headerFooter?: { isHeader: boolean; applyTo: number } };

/** Something that a reference can name. */
export interface ReferenceTarget {
  kind: ReferenceKind;
  /** The paragraph of the heading or the bookmark, or the paragraph that contains the object or the note. */
  place: ReferenceParagraph;
  /** The object, the note or the bookmark in that paragraph. `null` for a heading. */
  control: number | null;
  /** The outline level of a heading, from 1. It is 0 for other targets. */
  level: number;
  /** The number, or the name of a bookmark. It is empty if the target has none. */
  number: string;
  /** The heading, the caption, the note or the text of a bookmark. */
  text: string;
  /** The number that the page shows. 0 if it is not known. */
  page: number;
  /** What a reference to this can show. A footnote has no text, and an endnote has only its page and its number. */
  contents: ReferenceContent[];
}

/** A cross reference in the document. */
export interface CrossReferenceInfo {
  fieldId: number;
  place: ReferenceParagraph;
  control: number;
  /** The characters of the reference in its paragraph. */
  start: number;
  end: number;
  text: string;
  /** `null` if its form is not known. */
  kind: ReferenceKind | null;
  content: ReferenceContent | null;
  /** The reference is a link to its target. */
  link: boolean;
  /** The document has the target. */
  found: boolean;
}

/** A new reference. */
export interface NewReference {
  place: ReferenceParagraph;
  /** The number of characters before the reference in its paragraph. */
  offset: number;
  /** `offset` is the place of the caret, which also counts the objects in the line. */
  atCaret?: boolean;
  /** A value of `getReferenceTargets`. With `text`, nothing changes if an edit put another target at this place. */
  target: Pick<ReferenceTarget, 'kind' | 'place' | 'control'> & { text?: string };
  content: ReferenceContent;
  /** A click goes to the target. */
  link?: boolean;
}

export interface CrossReferenceInserted {
  ok: boolean;
  /** Why nothing changed. `noContent`: the target has no such value, for example no number. */
  reason?: 'insideField' | 'noTarget' | 'noContent';
  fieldId: number;
  start: number;
  end: number;
  text: string;
}

export interface CrossReferencesUpdated {
  ok: boolean;
  total: number;
  /** The number of references with a new text. */
  changed: number;
  /** The references that keep their old text, because the document has no such target or no such value. */
  unresolved: CrossReferenceInfo[];
}

/** The place that a link or a reference goes to. */
export interface ReferencePlace {
  place: ReferenceParagraph;
  control: number | null;
  /** The number of characters before the place in its paragraph. */
  offset: number;
  page: number;
}
