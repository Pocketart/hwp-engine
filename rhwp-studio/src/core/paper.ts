/** Paper sizes and lengths of a page. A length in a document is in HWPUNIT (7200 for each inch). */
import type { PageDef } from './types';

const HWPUNIT_PER_MM = 7200 / 25.4;
/** Programs round a size in different ways. This is 0.05 mm. */
const SAME_SIZE_HU = 15;

/** The upright papers in HWPUNIT, with the size in mm for a list. */
export const PAPER_SIZES: readonly { name: string; width: number; height: number; mm: string }[] = [
  { name: 'A4', width: 59528, height: 84188, mm: '210 × 297' },
  { name: 'A3', width: 84188, height: 119052, mm: '297 × 420' },
  { name: 'A5', width: 41952, height: 59528, mm: '148 × 210' },
  { name: 'A6', width: 29764, height: 41952, mm: '105 × 148' },
  { name: 'B4', width: 72852, height: 103180, mm: '257 × 364' },
  { name: 'B5', width: 51592, height: 72852, mm: '182 × 257' },
  { name: 'Letter', width: 61200, height: 79200, mm: '216 × 279' },
  { name: 'Legal', width: 61200, height: 100800, mm: '216 × 356' },
  { name: 'Executive', width: 52186, height: 75600, mm: '184 × 267' },
  { name: 'DL', width: 31182, height: 62362, mm: '110 × 220' },
  { name: 'C5', width: 45920, height: 64914, mm: '162 × 229' },
];

/** One decimal, as the page setup shows it. */
export function hwpunitToMm(value: number): number {
  return Math.round(value / HWPUNIT_PER_MM * 10) / 10;
}

export function mmToHwpunit(mm: number): number {
  return Math.round(mm * HWPUNIT_PER_MM);
}

/** The paper with this size, also if a program stored it on its side. */
export function paperOf(def: Pick<PageDef, 'width' | 'height'>): (typeof PAPER_SIZES)[number] | undefined {
  const same = (left: number, right: number) => Math.abs(left - right) <= SAME_SIZE_HU;
  return PAPER_SIZES.find(({ width, height }) =>
    (same(def.width, width) && same(def.height, height)) || (same(def.width, height) && same(def.height, width)));
}
