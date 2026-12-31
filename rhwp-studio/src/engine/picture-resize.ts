/**
 * The calculation of an object size, for Shift+arrow keys and for a drag of a handle.
 *
 * All functions are pure. `tests/picture-resize.test.ts` tests them, thus this module imports nothing.
 */

/** 개체 최소 크기 (≈1mm). 드래그 리사이즈 하한과 공용 (input-handler-picture.ts 에서 import). */
export const MIN_SIZE_HWP = 283;

export type ArrowKey = 'ArrowUp' | 'ArrowDown' | 'ArrowLeft' | 'ArrowRight';

/** 방향키 → 가로/세로 크기 증감 (한컴 정합: →/← 가로 증감, ↓/↑ 세로 증감) */
export function arrowResizeDelta(key: ArrowKey, step: number): { deltaW: number; deltaH: number } {
  switch (key) {
    case 'ArrowRight': return { deltaW: step, deltaH: 0 };
    case 'ArrowLeft':  return { deltaW: -step, deltaH: 0 };
    case 'ArrowDown':  return { deltaW: 0, deltaH: step };
    case 'ArrowUp':    return { deltaW: 0, deltaH: -step };
    // key 가 런타임 비검증 입력일 가능성 대비 안전망 — 변화 없음 (computeArrowResize 가 null 처리)
    default:           return { deltaW: 0, deltaH: 0 };
  }
}

export interface ArrowResizeResult {
  before: { width: number; height: number };
  after: { width: number; height: number };
}

/**
 * 현재 크기에 방향키 증감을 적용해 최소 크기로 클램프한 before/after 를 돌려준다.
 * 변화가 없으면(이미 최소 크기에서 더 줄이려는 경우) null.
 * 변경 축만 라운딩한다 — 비변경 축은 원값 그대로 둬 의도치 않은 보정/Undo 기록을 막는다.
 */
export function computeArrowResize(
  key: ArrowKey,
  width: number,
  height: number,
  step: number,
): ArrowResizeResult | null {
  if (!Number.isFinite(width) || !Number.isFinite(height) || step <= 0) return null;
  const { deltaW, deltaH } = arrowResizeDelta(key, step);
  const newW = deltaW === 0 ? width : Math.max(Math.round(width + deltaW), MIN_SIZE_HWP);
  const newH = deltaH === 0 ? height : Math.max(Math.round(height + deltaH), MIN_SIZE_HWP);
  if (newW === width && newH === height) return null;
  return {
    before: { width, height },
    after: { width: newW, height: newH },
  };
}

/** A box in page pixels, before the rotation of the object. */
export interface ResizeBox { x: number; y: number; w: number; h: number }

/** The result of a drag, in page pixels. */
export interface ResizedBox { x: number; y: number; width: number; height: number }

/**
 * The box of the object itself, before its rotation. The page layout gives the box around a turned picture
 * and the size of the picture. Both boxes have the same centre.
 */
export function unrotatedBox(item: ResizeBox & { unrotatedW?: number; unrotatedH?: number }): ResizeBox {
  const w = item.unrotatedW ?? item.w;
  const h = item.unrotatedH ?? item.h;
  return { x: item.x + (item.w - w) / 2, y: item.y + (item.h - h) / 2, w, h };
}

/** The box around an object that is turned about its centre. */
export function boxAround(box: ResizedBox, angleDeg: number): ResizedBox {
  const rad = angleDeg * Math.PI / 180;
  const cosA = Math.abs(Math.cos(rad));
  const sinA = Math.abs(Math.sin(rad));
  const width = box.width * cosA + box.height * sinA;
  const height = box.width * sinA + box.height * cosA;
  return { x: box.x + (box.width - width) / 2, y: box.y + (box.height - height) / 2, width, height };
}

export function isCornerHandle(dir: string): boolean {
  return dir === 'nw' || dir === 'ne' || dir === 'sw' || dir === 'se';
}

/**
 * A corner keeps the ratio of a picture, and Shift makes the width and the height free.
 * A selection of more than one object keeps its ratio if one of the objects is a picture.
 * Shapes, text boxes, charts and groups have no ratio of their own, thus they are always free.
 */
export function dragKeepsRatio(dir: string, types: readonly string[], shiftKey: boolean): boolean {
  return !shiftKey && isCornerHandle(dir) && types.includes('image');
}

/** The smallest scale at which no object becomes smaller than `MIN_SIZE_HWP`. It is never more than 1. */
export function smallestRatioScale(sizes: readonly { width: number; height: number }[]): number {
  let scale = 0;
  for (const { width, height } of sizes) {
    const side = Math.min(width, height);
    if (side > 0) scale = Math.max(scale, MIN_SIZE_HWP / side);
  }
  return Math.min(scale, 1);
}

/**
 * The box after a drag of the handle `dir` by `dx` and `dy` page pixels. The opposite corner or side
 * of the object stays in its place on the page, also if the object is rotated.
 *
 * With `ratioScale` the box keeps its ratio, and the value is the smallest permitted scale. Without
 * it, both directions are free, and a drag past the opposite side turns the box over.
 */
export function resizedBox(
  box: ResizeBox, dir: string, dx: number, dy: number, angleDeg = 0, ratioScale: number | null = null,
): ResizedBox {
  const MIN = 1;
  const rad = angleDeg * Math.PI / 180;
  const cosA = Math.cos(rad);
  const sinA = Math.sin(rad);
  // The movement along the axes of the object.
  const localDx = dx * cosA + dy * sinA;
  const localDy = -dx * sinA + dy * cosA;
  const signX = dir.includes('e') ? 1 : (dir.includes('w') ? -1 : 0);
  const signY = dir.includes('s') ? 1 : (dir.includes('n') ? -1 : 0);

  let valW = box.w + signX * localDx;
  let valH = box.h + signY * localDy;
  if (ratioScale !== null) {
    // The corner moves on the diagonal, at the point that is nearest to the pointer.
    const diagonal2 = box.w * box.w + box.h * box.h;
    const along = diagonal2 > 0 ? (signX * localDx * box.w + signY * localDy * box.h) / diagonal2 : 0;
    const smallest = Math.max(ratioScale, MIN / Math.max(box.w, box.h, MIN));
    const scale = Math.max(1 + along, smallest);
    valW = box.w * scale;
    valH = box.h * scale;
  }
  const least = ratioScale === null ? MIN : 0;
  const width = Math.max(Math.abs(valW), least);
  const height = Math.max(Math.abs(valH), least);

  // The centre moves by half of the change, along the axes of the object.
  const centreX = signX * (valW - box.w) / 2;
  const centreY = signY * (valH - box.h) / 2;
  const cx = box.x + box.w / 2 + centreX * cosA - centreY * sinA;
  const cy = box.y + box.h / 2 + centreX * sinA + centreY * cosA;
  return { x: cx - width / 2, y: cy - height / 2, width, height };
}

/**
 * The size of a picture that is not rotated, in HWPUNIT, for its box after a drag.
 *
 * The stored size and not the rounded box is the base. Thus a side handle does not touch the other
 * direction, and a corner keeps the ratio exactly. If the page shows the picture smaller, for example
 * because its table cell is narrow, the shown size is the base. A page that shows it larger has a scale
 * of its own, and it applies this scale to the new size too.
 */
export function resizedPictureSize(
  stored: { width: number; height: number }, box: ResizeBox, resized: ResizedBox, pxToHwp: number,
): { width: number; height: number } {
  const shown = { width: box.w * pxToHwp, height: box.h * pxToHwp };
  const asStored = shown.width >= stored.width - pxToHwp && shown.height >= stored.height - pxToHwp;
  const base = asStored ? stored : shown;
  const size = (value: number, from: number, to: number) =>
    to === from || from <= 0 ? Math.round(value) : Math.max(Math.round(value * to / from), MIN_SIZE_HWP);
  return {
    width: size(base.width, box.w, resized.width),
    height: size(base.height, box.h, resized.height),
  };
}

/** The size and the place of an object, in HWPUNIT. */
export type ResizedProps = {
  width: number; height: number; horzOffset: number; vertOffset: number;
  /** The size of a turned picture before its rotation. `width` and `height` are then the box around it. */
  unrotatedWidth?: number; unrotatedHeight?: number;
};

/** The place and both sizes of a turned picture after a drag. The file stores the box around the picture. */
export function resizedTurnedPicture(
  stored: { horzOffset: number; vertOffset: number }, box: ResizeBox, resized: ResizedBox, angleDeg: number, pxToHwp: number,
): ResizedProps {
  const size = (px: number) => Math.max(Math.round(px * pxToHwp), MIN_SIZE_HWP);
  const from = boxAround({ x: box.x, y: box.y, width: box.w, height: box.h }, angleDeg);
  const to = boxAround(resized, angleDeg);
  return {
    width: size(to.width),
    height: size(to.height),
    horzOffset: stored.horzOffset + Math.round((to.x - from.x) * pxToHwp),
    vertOffset: stored.vertOffset + Math.round((to.y - from.y) * pxToHwp),
    unrotatedWidth: size(resized.width),
    unrotatedHeight: size(resized.height),
  };
}

/** The new size and place of one object of a selection of more than one. All objects move and grow with the box. */
export function resizedMemberProps(
  member: { origWidth: number; origHeight: number; origHorzOffset: number; origVertOffset: number; bboxX: number; bboxY: number },
  box: ResizeBox, resized: ResizedBox, pxToHwp: number,
): ResizedProps {
  const scaleX = resized.width / box.w;
  const scaleY = resized.height / box.h;
  const x = resized.x + (member.bboxX - box.x) * scaleX;
  const y = resized.y + (member.bboxY - box.y) * scaleY;
  return {
    width: Math.max(Math.round(member.origWidth * scaleX), MIN_SIZE_HWP),
    height: Math.max(Math.round(member.origHeight * scaleY), MIN_SIZE_HWP),
    horzOffset: member.origHorzOffset + Math.round((x - member.bboxX) * pxToHwp),
    vertOffset: member.origVertOffset + Math.round((y - member.bboxY) * pxToHwp),
  };
}

/** The values that a drag changed, for the undo step. */
export function resizeRecord(
  stored: ResizedProps, resized: ResizedProps,
): { before: Record<string, unknown>; after: Record<string, unknown>; changed: boolean } {
  const before: Record<string, unknown> = {};
  const after: Record<string, unknown> = {};
  for (const key of ['width', 'height', 'horzOffset', 'vertOffset', 'unrotatedWidth', 'unrotatedHeight'] as const) {
    if (stored[key] === resized[key]) continue;
    before[key] = stored[key];
    after[key] = resized[key];
  }
  return { before, after, changed: Object.keys(after).length > 0 };
}

/** The cursor of a handle. It turns with the object, in steps of 45 degrees. */
export function getRotatedCursor(dir: string, angleDeg: number): string {
  const dirs = ['n', 'ne', 'e', 'se', 's', 'sw', 'w', 'nw'];
  const idx = dirs.indexOf(dir);
  if (idx === -1) return '';

  const normalizedAngle = ((angleDeg % 360) + 360) % 360;
  const shift = Math.round(normalizedAngle / 45);
  const rotatedDir = dirs[(idx + shift) % 8];

  const cursorMap: Record<string, string> = {
    n: 'ns-resize', s: 'ns-resize',
    e: 'ew-resize', w: 'ew-resize',
    nw: 'nwse-resize', se: 'nwse-resize',
    ne: 'nesw-resize', sw: 'nesw-resize',
  };
  return cursorMap[rotatedDir] ?? '';
}
