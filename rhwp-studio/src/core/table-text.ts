/** Text to a table, and a table to text. */
import type { ControlPlace } from './types';

/** What divides the text of two cells. `auto` is a tab, or three and more spaces. `spaces` is only the second one. */
export type SeparatorKind = 'auto' | 'tab' | 'comma' | 'space' | 'spaces' | 'lines' | 'characters' | 'word';
/** `characters` are single characters, and `word` is a text. All other kinds have no text. */
export interface Separator { kind: SeparatorKind; text?: string }

/** A part of one list of paragraphs. The offsets are places of the caret. */
export interface ParagraphRange {
  place: ControlPlace;
  start: number;
  /** The last paragraph, in the same list as the first one. */
  endPara: number;
  end: number;
}

export interface TableFromText { ok: boolean; paraIdx: number; controlIdx: number; rows: number; columns: number }
export interface TextFromTable { ok: boolean; paraIdx: number; endParaIdx: number }
