/**
 * 가운데 정렬된 눈금자 라벨이 용지 범위 안에 온전히 들어오는지 판정한다.
 *
 * 용지 끝 tick과 경계선은 그대로 그리되, 끝점에 중심을 둔 숫자가 용지 밖으로
 * 넘치는 경우 라벨만 숨기기 위한 순수 좌표 계약이다.
 */
export function isRulerLabelInsidePage(
  centerX: number,
  labelWidth: number,
  pageLeft: number,
  pageWidth: number,
): boolean {
  if (![centerX, labelWidth, pageLeft, pageWidth].every(Number.isFinite)) return false;
  if (labelWidth < 0 || pageWidth < 0) return false;

  const halfLabelWidth = labelWidth / 2;
  const pageRight = pageLeft + pageWidth;
  return centerX - halfLabelWidth >= pageLeft
    && centerX + halfLabelWidth <= pageRight;
}

/** The width of one digit of a number in the ruler, in CSS px, and the room that a number needs at each side. */
const DIGIT_WIDTH = 5.7;
const ROOM = 1.5;

/** Does the small line stand free, or does it touch the nearest number? A number stands at each `labelStepMm`, but not at 0. */
export function isRulerTickFree(mm: number, labelStepMm: number, mmPx: number): boolean {
  const labelMm = Math.round(mm / labelStepMm) * labelStepMm;
  if (labelMm === 0) return true;
  return Math.abs(mm - labelMm) * mmPx >= (String(labelMm / 10).length * DIGIT_WIDTH) / 2 + ROOM;
}
