/** The place of a picture beside the text: a letter of the text, or a floating object with one of four wraps. */
import type { WasmBridge } from '@/core/wasm-bridge';
import { getObjectProps, setObjectProps, type ObjectPropsRef } from './object-props';

export const FLOATING_WRAPS = ['Square', 'TopAndBottom', 'BehindText', 'InFrontOfText'] as const;
export type PictureWrap = 'InText' | (typeof FLOATING_WRAPS)[number];

interface PageBox { pageIndex: number; x: number; y: number }

const HWPUNIT_PER_PX = 75;

export function pictureWrap(props: Record<string, unknown>): PictureWrap {
  if (props.treatAsChar) return 'InText';
  return FLOATING_WRAPS.find((wrap) => wrap === props.textWrap) ?? 'Square';
}

/**
 * Changes the wrap of a picture. A picture that leaves the text stays at its place on the page.
 * The result is `false` if the picture has this wrap already.
 */
export function setPictureWrap(
  wasm: WasmBridge, ref: ObjectPropsRef, wrap: PictureWrap, boxOf: () => PageBox | null,
): boolean {
  const now = pictureWrap(getObjectProps(wasm, ref));
  if (now === wrap) return false;
  if (wrap === 'InText') {
    setObjectProps(wasm, ref, { treatAsChar: true });
    return true;
  }
  if (now !== 'InText') {
    setObjectProps(wasm, ref, { textWrap: wrap });
    return true;
  }
  const before = boxOf();
  setObjectProps(wasm, ref, {
    treatAsChar: false, textWrap: wrap,
    horzRelTo: 'Column', horzAlign: 'Left', horzOffset: 0,
    vertRelTo: 'Para', vertAlign: 'Top', vertOffset: 0,
  });
  const after = boxOf();
  if (before && after && before.pageIndex === after.pageIndex) {
    const horzOffset = Math.max(0, Math.round((before.x - after.x) * HWPUNIT_PER_PX));
    const vertOffset = Math.max(0, Math.round((before.y - after.y) * HWPUNIT_PER_PX));
    if (horzOffset > 0 || vertOffset > 0) setObjectProps(wasm, ref, { horzOffset, vertOffset });
  }
  return true;
}
