/** 정렬: lines of text or rows of a table in a new order. */
import type { ControlPlace } from './types';
import type { ParagraphRange, Separator } from './table-text';

export const SORT_KINDS = ['letters', 'lettersDown', 'number', 'numberDown', 'date', 'dateDown', 'code', 'codeDown'] as const;
export type SortKind = (typeof SORT_KINDS)[number];

/** Field 0 is the whole line. A field is a part of a line between two separators, or a cell of a row. */
export interface SortKey { field: number; kind: SortKind }

export interface SortLines { kind: 'lines'; range: ParagraphRange; separator: Separator; /** Some separators without text between them are one. */ join: boolean }
/** `cells`: the first row, the first column, the last row and the last column. Null for the whole table. */
export interface SortRows { kind: 'rows'; place: ControlPlace; control: number; cells: [number, number, number, number] | null }
export type SortPart = SortLines | SortRows;

export interface SortOptions {
  /** Compares from the last character to the first one. */
  backwards: boolean;
  /** Compares the last consonant of a syllable first, then the vowel, then the first consonant. */
  finalFirst: boolean;
  /** The first year for a date with two digits for the year. */
  firstYear: number;
  /** The year of a date that has only a month and a day. */
  thisYear: number;
}

/** The number of lines, and the text of each field. Or why a sort is not possible: fewer than two lines, or merged cells. */
export type SortInfo = { lines: number; fields: string[]; problem?: undefined } | { problem: 'lines' | 'form' };
