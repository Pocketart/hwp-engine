/** The texts of a comparison: the names of the changes, and the values of both documents, in the language of the interface. */
import { t } from '../i18n/index.ts';
import type { DiffItem, DiffKind } from './types.ts';

/** The engine of the comparison writes this for a value that does not exist. Stored snapshots contain it, so it never changes. */
export const NO_VALUE = '(없음)';

const FIELDS: Record<string, string> = {
  r: 'compare.field.row',
  c: 'compare.field.column',
  text: 'compare.field.text',
  tprev: 'compare.field.text',
  cprev: 'compare.field.cellText',
  props: 'compare.field.properties',
  box: 'compare.field.size',
  crop: 'compare.field.crop',
  effect: 'compare.field.effect',
  bc: 'compare.field.brightness',
  rot: 'compare.field.rotation',
  flip: 'compare.field.flip',
  wrap: 'compare.field.wrapping',
  rel: 'compare.field.reference',
  pix: 'compare.field.look',
  idx: 'compare.field.position',
  controls: 'compare.field.objects',
};

const FLIPS: Record<string, string> = {
  '10': 'compare.value.flipHorizontal',
  '01': 'compare.value.flipVertical',
  '11': 'compare.value.flipBoth',
  '00': 'compare.noValue',
};

/** Values that are only for the comparison: hashes and signatures. */
const INTERNAL = new Set(['txt', 'sig', 'csha']);
/** Values without a meaning for the user if there is nothing to compare them with. */
const HIDDEN = new Set(['props', 'pix', 'cprev', 'tprev']);

export const escapeHtml = (text: string): string =>
  text.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');

export const withLabel = (label: string, value: string): string => t('format.labelValue', { p1: label, p2: value });

export function kindLabel(kind: DiffKind): string {
  return t(kind === 'paragraphMeta' ? 'compare.kind.paragraph' : `compare.kind.${kind}`);
}

/** The name of a value such as `box`, or the name itself if the interface has no text for it. */
export function fieldLabel(key: string): string {
  return FIELDS[key] ? t(FIELDS[key]) : key;
}

/** `r2c3` is the cell in row 2 and column 3. */
export function cellLabel(cell: string): string {
  const place = /^r(\d+)c(\d+)$/i.exec(cell);
  return place ? t('compare.cell', { p1: place[1], p2: place[2] }) : cell;
}

/** Reads `r=2 c=3 cprev="r1c1=text"`. */
export function parseSummary(summary: string): Record<string, string> {
  const values: Record<string, string> = {};
  for (const [, key, raw] of summary.matchAll(/([a-z]+)=("[^"]*"|[^\s]+)/g)) {
    values[key] = raw.startsWith('"') && raw.endsWith('"') ? raw.slice(1, -1) : raw;
  }
  return values;
}

/** Reads the texts or the hashes of cells: `r1c1=text&r1c2=text`. Old snapshots use `;` and `:`. */
export function parseCells(value: string | undefined): Map<string, string> {
  const cells = new Map<string, string>();
  if (!value || value === NO_VALUE) return cells;
  const all = value.replaceAll('&amp;', '&');
  for (const part of all.split(all.includes('&') ? '&' : ';')) {
    const cut = part.includes('=') ? part.indexOf('=') : part.indexOf(':');
    if (cut <= 0) continue;
    const raw = part.slice(cut + 1).trim();
    let text = raw;
    try {
      text = decodeURIComponent(raw);
    } catch {
      // The text itself contains a percent sign.
    }
    cells.set(part.slice(0, cut).trim(), text);
  }
  return cells;
}

/** The keys with different values in both maps. */
export function changedKeys(left: Map<string, string>, right: Map<string, string>): string[] {
  return [...new Set([...left.keys(), ...right.keys()])].filter((key) => (left.get(key) ?? '') !== (right.get(key) ?? ''));
}

/** One value for the user. The result is text, not HTML. */
export function formatValue(key: string, value: string | undefined): string {
  if (!value || value === NO_VALUE) return t('compare.noValue');
  if (key === 'box') return value.replace(/^(-?\d+)x(-?\d+)$/, '$1px × $2px');
  if (key === 'rot') return `${value}°`;
  if (key === 'flip') return FLIPS[value] ? t(FLIPS[value]) : value;
  if (key === 'crop') {
    const [p1, p2, p3, p4, more] = value.split(',');
    return p4 !== undefined && more === undefined ? t('compare.value.crop', { p1, p2, p3, p4 }) : value;
  }
  if (key === 'bc') {
    const [p1, p2] = value.split('/');
    return p2 !== undefined ? t('compare.value.brightness', { p1, p2 }) : value;
  }
  return value;
}

/** A text of a document in one line, with a sign for each line break and each tab. */
export function previewText(text: string): string {
  const line = text.trim().replaceAll('\t', '⇥ ').replace(/\r?\n/g, ' ↵ ').replace(/\s{2,}/g, ' ');
  if (!line || line === NO_VALUE) return t('compare.noValue');
  return line.length <= 140 ? line : `${line.slice(0, 139)}…`;
}

/** The values of an object, one in each line, with names that the user knows. `cells` is the number of cells to show. */
export function objectLines(summary: string, cells: number): string[] {
  const values = parseSummary(summary);
  const texts = [...parseCells(values.cprev)];
  const lines = texts.slice(0, cells).map(([cell, text]) => withLabel(cellLabel(cell), text));
  if (cells > 0 && texts.length > cells) lines.push(t('compare.moreCells', { p1: texts.length - cells }));
  for (const [key, value] of Object.entries(values)) {
    if (!FIELDS[key] || HIDDEN.has(key) || !value || value === NO_VALUE || value === 'nobox') continue;
    lines.push(withLabel(fieldLabel(key), formatValue(key, value)));
  }
  return lines;
}

/** The changed cells of a table on both sides, or `null` if the summaries have no texts of cells. */
export function changedCellLines(left: string, right: string): { left: string; right: string } | null {
  const cellsOf = (summary: string) => {
    const { cprev, tprev } = parseSummary(summary);
    return parseCells(cprev && cprev !== NO_VALUE ? cprev : tprev);
  };
  const before = cellsOf(left);
  const after = cellsOf(right);
  if (before.size === 0 && after.size === 0) return null;
  const place = (cell: string) => {
    const [, row, column] = /^r(\d+)c(\d+)$/i.exec(cell) ?? [];
    return Number(row) * 1e6 + Number(column);
  };
  const cells = changedKeys(before, after).sort((a, b) => place(a) - place(b) || a.localeCompare(b));
  if (cells.length === 0) return { left: t('compare.sameCellText'), right: t('compare.sameCellText') };
  const lines = (texts: Map<string, string>) =>
    cells.map((cell) => withLabel(cellLabel(cell), texts.get(cell) ?? t('compare.noValue'))).join('\n');
  return { left: lines(before), right: lines(after) };
}

function objectPreview(summary: string): string {
  return previewText(objectLines(summary, 0).join(', ') || (summary.includes('=') ? '' : summary));
}

function cellChanges(left: Record<string, string>, right: Record<string, string>): string {
  const before = parseCells(left.cprev);
  const after = parseCells(right.cprev);
  const hashes = changedKeys(parseCells(left.csha), parseCells(right.csha));
  const cells = hashes.length > 0 ? hashes : changedKeys(before, after);
  const text = (value: string | undefined) => value === '' ? t('compare.emptyCell') : value ?? t('compare.noValue');
  return cells.filter((cell) => before.get(cell) !== after.get(cell)).slice(0, 3)
    .map((cell) => `${withLabel(cellLabel(cell), text(before.get(cell)))} → ${text(after.get(cell))}`)
    .join(' / ');
}

function valueLines(item: DiffItem): string[] {
  const left = parseSummary(item.leftPreview);
  const right = parseSummary(item.rightPreview);
  const lines: string[] = [];
  for (const key of new Set([...Object.keys(left), ...Object.keys(right)])) {
    if (INTERNAL.has(key) || (left[key] ?? NO_VALUE) === (right[key] ?? NO_VALUE)) continue;
    const cells = key === 'cprev' ? cellChanges(left, right) : '';
    lines.push(withLabel(fieldLabel(key), cells || `${formatValue(key, left[key])} → ${formatValue(key, right[key])}`));
  }
  if (lines.length > 0) return lines.slice(0, 4);
  const changed = changedKeys(parseCells(left.csha), parseCells(right.csha)).length;
  return changed > 0 ? [t('compare.changedCells', { p1: changed }), t('compare.changedCellsHidden')] : [];
}

/** One change in the list of a comparison, as HTML. */
export function diffItemHtml(item: DiffItem, location: string | null): string {
  const isText = item.kind === 'text';
  const preview = isText ? previewText : objectPreview;
  const parts = [`<strong>[${escapeHtml(kindLabel(item.kind))}] ${escapeHtml(item.title)}${
    location ? ` <span class="compare-result-location">(${escapeHtml(location)})</span>` : ''}</strong>`];
  const before = preview(item.leftPreview);
  const after = preview(item.rightPreview);
  if (item.severity !== 'modified') {
    parts.push(`<div class="compare-result-preview">${escapeHtml(item.severity === 'added' ? after : before)}</div>`);
  } else if (isText) {
    if (before !== after) {
      const line = (label: string, value: string) =>
        `<div class="compare-result-kv-line"><span class="k">${escapeHtml(label)}</span><span class="v">${escapeHtml(value)}</span></div>`;
      parts.push(`<div class="compare-result-kv compare-result-kv-text">${
        line(t('compare.valueBefore'), before)}${line(t('compare.valueAfter'), after)}</div>`);
    }
  } else {
    const lines = valueLines(item);
    if (lines.length > 0) {
      parts.push(`<div class="compare-result-kv">${[withLabel(t('compare.changedValues'), ''), ...lines].map(escapeHtml).join('<br/>')}</div>`);
    }
  }
  if (item.inlineTextDiff) parts.push(`<div class="compare-result-inline-diff">${escapeHtml(item.inlineTextDiff)}</div>`);
  return parts.join('');
}
