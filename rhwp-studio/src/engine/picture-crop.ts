/**
 * The calculation of a crop: from the values of the file to boxes on the page, and back.
 *
 * All functions are pure. `tests/picture-crop.test.ts` tests them.
 */
import { MIN_SIZE_HWP } from './picture-resize.ts';

/** The full size of a picture and the amounts that are cut from its sides, in the units of the file. */
export interface PictureCropValues {
  width: number;
  height: number;
  left: number;
  top: number;
  right: number;
  bottom: number;
  horzFlip: boolean;
  vertFlip: boolean;
  /** The inner margin of the frame on the left, the top, the right and the bottom, as a part of the frame. */
  inset: [number, number, number, number];
}

export interface CropCuts { left: number; top: number; right: number; bottom: number }

/** A box in page pixels. */
export interface CropBox { x: number; y: number; w: number; h: number }

/** The full picture and its visible part on the page. */
export interface CropView { full: CropBox; window: CropBox }

/** One page pixel in HWPUNIT. */
const PX_TO_HWP = 75;

/** A flipped picture shows its left side on the right. This is also the way back. */
function mirrored(cuts: CropCuts, horz: boolean, vert: boolean): CropCuts {
  return {
    left: horz ? cuts.right : cuts.left,
    right: horz ? cuts.left : cuts.right,
    top: vert ? cuts.bottom : cuts.top,
    bottom: vert ? cuts.top : cuts.bottom,
  };
}

/** Where the full picture is, if the page shows the visible part in `frame`. */
export function cropView(crop: PictureCropValues, frame: CropBox): CropView {
  const [left, top, right, bottom] = crop.inset;
  const window = {
    x: frame.x + frame.w * left,
    y: frame.y + frame.h * top,
    w: frame.w * (1 - left - right),
    h: frame.h * (1 - top - bottom),
  };
  const scaleX = window.w / (crop.width - crop.left - crop.right);
  const scaleY = window.h / (crop.height - crop.top - crop.bottom);
  const shown = mirrored(crop, crop.horzFlip, crop.vertFlip);
  return {
    window,
    full: {
      x: window.x - shown.left * scaleX,
      y: window.y - shown.top * scaleY,
      w: crop.width * scaleX,
      h: crop.height * scaleY,
    },
  };
}

/** Moves one end of a side. It stays in the picture, and the visible part does not become too small. */
function dragEnds(
  [start, end]: [number, number], [least, most]: [number, number], [moveStart, moveEnd]: [boolean, boolean], by: number,
): [number, number] {
  // A visible part that is already smaller than the limit can become larger, but not smaller.
  const size = Math.min(MIN_SIZE_HWP / PX_TO_HWP, end - start);
  if (moveStart) return [Math.min(Math.max(start + by, Math.min(least, start)), end - size), end];
  if (moveEnd) return [start, Math.max(Math.min(end + by, Math.max(most, end)), start + size)];
  return [start, end];
}

/** The visible part after a drag of the handle `dir` by `dx` and `dy` page pixels. */
export function dragCropWindow(view: CropView, dir: string, dx: number, dy: number): CropBox {
  const { full, window } = view;
  const [x, right] = dragEnds(
    [window.x, window.x + window.w], [full.x, full.x + full.w], [dir.includes('w'), dir.includes('e')], dx,
  );
  const [y, bottom] = dragEnds(
    [window.y, window.y + window.h], [full.y, full.y + full.h], [dir.includes('n'), dir.includes('s')], dy,
  );
  return { x, y, w: right - x, h: bottom - y };
}

/** The amounts to cut for a visible part. A side that did not move keeps its exact amount. */
export function cropCuts(crop: PictureCropValues, start: CropView, window: CropBox): CropCuts {
  const { full } = start;
  const before = mirrored(crop, crop.horzFlip, crop.vertFlip);
  const cut = (amount: number, moved: number, unitsPerPixel: number, end: number) => {
    if (Math.abs(moved) < 1e-6) return amount;
    // The end of the picture is exactly zero, so that a full picture is full.
    return Math.abs(end) < 1e-6 ? 0 : Math.round(amount + moved * unitsPerPixel);
  };
  const unitsX = crop.width / full.w;
  const unitsY = crop.height / full.h;
  const old = start.window;
  return mirrored({
    left: cut(before.left, window.x - old.x, unitsX, window.x - full.x),
    top: cut(before.top, window.y - old.y, unitsY, window.y - full.y),
    right: cut(before.right, old.x + old.w - window.x - window.w, unitsX, full.x + full.w - window.x - window.w),
    bottom: cut(before.bottom, old.y + old.h - window.y - window.h, unitsY, full.y + full.h - window.y - window.h),
  }, crop.horzFlip, crop.vertFlip);
}

export function isCropped(crop: CropCuts): boolean {
  return crop.left > 0 || crop.top > 0 || crop.right > 0 || crop.bottom > 0;
}
