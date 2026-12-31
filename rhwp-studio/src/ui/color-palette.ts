/** The palettes of the toolbar: a first color without a name of its own, any color, and rows of colors. */
import { t } from '../i18n/index.ts';

/** The colors of the highlighter in Hancom's program. */
export const HIGHLIGHT_COLORS = [
  ['#ff0000', '#ff8000', '#ffff00', '#80ff00', '#00ff00', '#00ff80', '#00ffff'],
  ['#0080ff', '#0000ff', '#8000ff', '#ff00ff', '#ff0080', '#c0c0c0', '#808080'],
  ['#ff9999', '#ffcc99', '#ffff99', '#ccff99', '#99ff99', '#99ffcc', '#99ffff'],
  ['#99ccff', '#9999ff', '#cc99ff', '#ff99ff', '#ff99cc', '#e0e0e0', '#404040'],
  ['#cc0000', '#cc6600', '#cccc00', '#66cc00', '#00cc00', '#00cc66', '#00cccc'],
  ['#0066cc', '#0000cc', '#6600cc', '#cc00cc', '#cc0066', '#999999', '#000000'],
];

/** Colors that a person can read on white paper come first. The two last rows are for dark cells. */
export const TEXT_COLORS = [
  ['#000000', '#404040', '#666666', '#808080', '#a6a6a6', '#d9d9d9', '#ffffff'],
  ['#c00000', '#c55a11', '#bf8f00', '#2e7d32', '#00796b', '#1565c0', '#6a1b9a'],
  ['#ff0000', '#ed7d31', '#ffc000', '#00b050', '#00b0f0', '#0070c0', '#7030a0'],
  ['#7f1d1d', '#7c2d12', '#713f12', '#14532d', '#134e4a', '#1e3a8a', '#4c1d95'],
  ['#fca5a5', '#fdba74', '#fde047', '#86efac', '#67e8f9', '#93c5fd', '#d8b4fe'],
];

export function fillPalette(
  panel: HTMLElement,
  picker: HTMLInputElement,
  options: { colors: string[][]; plain: { label: string; color: string }; onPick(color: string): void },
): void {
  const button = (className: string, onClick: () => void): HTMLButtonElement => {
    const element = document.createElement('button');
    element.type = 'button';
    element.className = className;
    element.addEventListener('mousedown', (event) => event.preventDefault());
    element.addEventListener('click', onClick);
    return element;
  };

  const actions = document.createElement('div');
  actions.className = 'sb-palette-actions';
  const plain = button('sb-palette-action', () => options.onPick(options.plain.color));
  plain.textContent = options.plain.label;
  const other = button('sb-palette-action', () => picker.click());
  other.textContent = t('dialog.toolbar.btnOther.text');
  actions.append(plain, other);
  picker.addEventListener('input', () => options.onPick(picker.value));

  const grid = document.createElement('div');
  grid.className = 'sb-palette-grid';
  for (const color of options.colors.flat()) {
    const swatch = button('sb-hl-swatch', () => options.onPick(color));
    swatch.style.background = color;
    swatch.title = color;
    grid.append(swatch);
  }
  panel.prepend(actions, grid);
}
