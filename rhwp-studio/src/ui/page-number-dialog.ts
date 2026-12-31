import { openFormDialog } from './form-dialog';
import { checkField, choiceField, make, selectField } from './panel-controls';
import type { PageNumberPlace } from '@/core/types';
import { t } from '../i18n/index.ts';

/** The numbers of the engine. The order is the one of Hancom's dialog: the top, the bottom, then the pages that face. */
const PLACES = {
  1: 'topLeft', 2: 'topCenter', 3: 'topRight', 7: 'topOutside', 9: 'topInside',
  4: 'bottomLeft', 5: 'bottomCenter', 6: 'bottomRight', 8: 'bottomOutside', 10: 'bottomInside', 0: 'none',
} as const;
const ORDER = [1, 2, 3, 7, 9, 4, 5, 6, 8, 10, 0] as const;

/** The number formats of the file, with an example. The numbers of the list are those of the engine. */
const FORMATS: readonly (readonly [string, string])[] = [
  ['0', '1, 2, 3'], ['1', '①, ②, ③'], ['2', 'I, II, III'], ['3', 'i, ii, iii'], ['4', 'A, B, C'], ['5', 'a, b, c'],
  ['8', '가, 나, 다'], ['10', 'ㄱ, ㄴ, ㄷ'], ['12', '일, 이, 삼'], ['13', '一, 二, 三'],
];

const SVG = 'http://www.w3.org/2000/svg';
/** A small page, or two pages that face, with a line where the number is. */
function picture(place: number): SVGSVGElement {
  const svg = document.createElementNS(SVG, 'svg');
  const pages = place >= 7 ? 2 : 1;
  svg.setAttribute('viewBox', `0 0 ${pages * 24 + 2} 32`);
  svg.setAttribute('aria-hidden', 'true');
  const rect = (x: number, y: number, width: number, height: number, name: string): void => {
    const box = document.createElementNS(SVG, 'rect');
    for (const [key, value] of Object.entries({ x, y, width, height, class: name })) box.setAttribute(key, String(value));
    svg.append(box);
  };
  const top = place === 1 || place === 2 || place === 3 || place === 7 || place === 9;
  for (let page = 0; page < pages; page++) {
    const left = page * 24 + 2;
    rect(left, 1, 20, 30, 'pn-paper');
    if (place === 0) continue;
    // The page at the left has the outside at its left. Its number is then the one of an even page.
    const outside = place === 7 || place === 8;
    const side = pages === 2 ? (outside === (page === 0) ? 0 : 2) : (place - 1) % 3;
    rect(left + [3, 7, 11][side], top ? 4 : 26, 6, 2, 'pn-number');
  }
  return svg;
}

/** 쪽 > 쪽 번호 매기기. A section without a number starts with the choice of Hancom's program: below, in the middle, "- 1 -". */
export function openPageNumberDialog(now: PageNumberPlace | null, apply: (place: PageNumberPlace) => void): void {
  const next: PageNumberPlace = now ?? { position: 5, format: 0, dash: true };
  const place = choiceField({
    label: t('dialog.pageNumber.place'),
    choices: ORDER.map((value) => ({ value: String(value), text: t(`dialog.pageNumber.place.${PLACES[value]}`) })),
    onChange: (value) => { next.position = Number(value); sync(); },
  });
  place.element.classList.add('sp-with-icons', 'page-number-places');
  ORDER.forEach((value, index) => place.element.children[index].querySelector('span')!.before(picture(value)));
  const format = selectField({ label: t('dialog.pageNumber.format'), choices: FORMATS, onChange: (value) => { next.format = Number(value); } });
  const dash = checkField({ label: t('dialog.pageNumber.dash'), onChange: (on) => { next.dash = on; } });
  const sync = (): void => { format.element.inert = dash.element.inert = next.position === 0; };
  place.set(String(next.position));
  // A format that the list does not have stays as it is.
  if (!FORMATS.some(([value]) => value === String(next.format))) format.select.append(new Option(String(next.format), String(next.format)));
  format.set(String(next.format));
  dash.set(next.dash);
  sync();
  openFormDialog({
    title: t('dialog.pageNumber.title'),
    width: 460,
    parts: [make('h3', 'sp-heading', t('dialog.pageNumber.place')), place.element, format.element, dash.element],
    confirm: () => apply(next),
  });
}
