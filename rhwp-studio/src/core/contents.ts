/** The table of contents. */

/** What a new table of contents collects, and how it shows it. Each option that you leave out has the value in brackets. */
export interface TableOfContentsOptions {
  /** Headings (true). */
  headings?: boolean;
  /** Collect the paragraphs with an outline level (true). */
  outline?: boolean;
  /** The number of outline levels, 1 to 10 (3). */
  levels?: number;
  /** Also collect the paragraphs with these styles ([]). As in Hancom's program, the lines then have no links. */
  styles?: string[];
  /** Also collect the paragraphs with the code "show in the table of contents" (false). */
  titleMarks?: boolean;
  /** The lists of the captions (false). */
  tables?: boolean;
  pictures?: boolean;
  equations?: boolean;
  /** The line before the page number: a number of a line type, 0 for none (3, a dashed line). */
  leader?: number;
  /** Use the automatic tab at the right edge. It has no leader line (false). */
  autoTabRight?: boolean;
  /** Each line is a link to its heading (true). */
  links?: boolean;
  /** Put a title above each list (true). */
  titles?: boolean;
}

/** A table of contents in the document. */
export interface TableOfContentsInfo extends Required<Omit<TableOfContentsOptions, 'titles'>> {
  fieldId: number;
  /** The first paragraph. */
  place: { section: number; para: number; cellPath: [number, number, number][] };
  /** The last paragraph, in the same list of paragraphs. */
  endPara: number;
  /** False if its form is not known. Then an update changes nothing. */
  canUpdate: boolean;
}

/** What a create or an update did. */
export interface TableOfContentsResult {
  ok: boolean;
  /** Why nothing changed. */
  reason?: 'noTargets' | 'insideField' | 'notFound' | 'unknownFormat';
  fieldId: number;
  section: number;
  /** The first and the last paragraph. */
  para: number;
  endPara: number;
  /** The number of lines with a page number. */
  entries: number;
  /** The lines that are new. */
  added: string[];
  /** The lines that are gone. */
  removed: string[];
  /** The number of old lines with another text or page number. */
  changed: number;
  /** Headings and captions before the table of contents that an update did not add, because the list had no line for one there. */
  skipped: string[];
}
