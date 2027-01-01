/** The look of the comments of a section, as `getMemoShape` of the engine gives it. */
import { LINE_WIDTHS } from './line-choices.ts';

export interface MemoShape {
  /** HWPUNIT */
  width: number;
  /** 0: no line. The other numbers are those of `LINE_KINDS`. */
  lineType: number;
  /** The place in `MEMO_LINE_WIDTHS` */
  lineWidth: number;
  lineColor: string;
  fillColor: string;
  activeColor: string;
}

/** Hancom's program permits 210 mm. */
export const MOST_MEMO_WIDTH_MM = 210;
/** The list of Hancom's program for comments has no 0.5 mm. */
export const MEMO_LINE_WIDTHS = LINE_WIDTHS.filter((mm) => mm !== 0.5);

const STYLES: Record<number, string> = { 0: 'none', 1: 'solid', 2: 'dashed', 3: 'dotted', 4: 'dashed', 5: 'dashed', 6: 'dashed', 7: 'dotted', 12: 'solid' };
const PX_PER_MM = 96 / 25.4;

/** The border of a comment in the margin. CSS shows a double line only from 3 pixels. */
export function memoBorder({ lineType, lineWidth }: Pick<MemoShape, 'lineType' | 'lineWidth'>): { style: string; width: number } {
  const style = STYLES[lineType] ?? 'double';
  const width = Math.min(6, Math.max(style === 'double' ? 3 : 1, Math.round((MEMO_LINE_WIDTHS[lineWidth] ?? 0.1) * PX_PER_MM)));
  return { style, width: style === 'none' ? 0 : width };
}
