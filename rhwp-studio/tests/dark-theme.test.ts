/** The dark theme: greys without a tint, near black, with enough contrast (WCAG AA) for each text on each surface. */
import test from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';

const root = new URL('../', import.meta.url);
const read = (path: string): string => readFileSync(new URL(path, root), 'utf8');

/** The colors of the dark blocks, by the name of the token. */
const tokens = new Map<string, string>();
for (const file of ['src/styles/base.css', 'src/styles/brand.css']) {
  for (const block of read(file).matchAll(/:root\[data-theme-effective="dark"\] \{([\s\S]*?)\n\}/g)) {
    for (const [, name, color] of block[1].matchAll(/--([\w-]+): (#[0-9a-f]{6});/g)) tokens.set(name, color);
  }
}
const channels = (color: string): number[] => [1, 3, 5].map((at) => parseInt(color.slice(at, at + 2), 16));
const luminance = (color: string): number => {
  const [r, g, b] = channels(color).map((value) => (value / 255 <= 0.04045 ? value / 255 / 12.92 : ((value / 255 + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
const contrast = (left: string, right: string): number => {
  const [light, dark] = [luminance(left), luminance(right)].sort((a, b) => b - a);
  return (light + 0.05) / (dark + 0.05);
};
const token = (name: string): string => {
  const color = tokens.get(name);
  assert.ok(color, `the dark theme has a color for --${name}`);
  return color;
};

const SURFACES = ['ui-bg', 'ui-bg-light', 'ui-surface', 'ui-surface-raised', 'ui-surface-muted', 'ui-toolbar', 'ui-hover', 'doc-workspace'];

test('the greys have no tint', () => {
  const greys = [...tokens.keys()].filter((name) =>
    /^(ui-(bg|surface|border|text|hover|active|toolbar|toast|note|menu)|doc-(workspace|page-line)|ruler-(bg|body|tick|line|text)|table-selection-marker-single)/.test(name));
  assert.ok(greys.length >= 30, `${greys.length} greys`);
  for (const name of greys) {
    const values = channels(token(name));
    assert.ok(Math.max(...values) - Math.min(...values) <= 2, `--${name}: ${token(name)}`);
  }
});

test('the surfaces are near black, and one is lighter than what is behind it', () => {
  for (const name of SURFACES) assert.ok(channels(token(name))[0] <= 0x2a, `--${name}: ${token(name)}`);
  const order = ['doc-workspace', 'ui-bg', 'ui-surface', 'ui-toolbar', 'ui-surface-raised', 'ui-hover', 'ui-toolbar-hover'].map((name) => channels(token(name))[0]);
  assert.deepEqual(order, [...order].sort((a, b) => a - b));
});

test('each text has the contrast of WCAG AA on each surface', () => {
  for (const surface of SURFACES) {
    for (const [text, least] of [['ui-text', 7], ['ui-text-secondary', 7], ['ui-text-muted', 4.5], ['ui-text-hint', 4.5], ['ui-text-placeholder', 4], ['ui-link', 4.5], ['accent-strong', 4.5], ['focus-ring', 3]] as const) {
      const value = contrast(token(text), token(surface));
      assert.ok(value >= least, `--${text} on --${surface}: ${value.toFixed(2)}`);
    }
  }
  for (const surface of ['ui-selected', 'ui-accent-bg', 'ui-accent-bg-light']) {
    assert.ok(contrast(token('accent-strong'), token(surface)) >= 4.5, `the accent text on --${surface}`);
    assert.ok(contrast(token(surface), token('ui-surface')) >= 1.15, `--${surface} is visible on a panel`);
  }
  assert.ok(contrast(token('ui-text-on-accent'), token('ui-primary')) >= 4.5, 'the text of the filled button');
});

test('no code draws the interface with a blue grey of its own', () => {
  const slate = /#(0f172a|16181f|1e293b|253349|334155|475569|64748b|708099|94a3b8)\b/i;
  const walk = (path: string): string[] => readdirSync(new URL(path, root), { withFileTypes: true })
    .flatMap((entry) => (entry.isDirectory() ? walk(`${path}${entry.name}/`) : [`${path}${entry.name}`]));
  const found = [...walk('src/ui/'), ...walk('src/command/'), ...walk('src/styles/'), ...walk('src/ai/'), 'public/theme-init.js']
    .filter((path) => /\.(ts|css|js)$/.test(path) && slate.test(read(path)));
  assert.deepEqual(found, []);
});

test('the color of the browser frame is that of the top bar', () => {
  assert.match(read('public/theme-init.js'), new RegExp(`'${token('ui-bg')}'`));
});

test('the frame and the title of a dialog have no color of their own', () => {
  for (const [file, selectors] of [['dialogs', ['.dialog-wrap', '.dialog-title']], ['find-dialog', ['.find-dialog', '.find-dialog-title']], ['shape-picker', ['.shape-picker']]] as const) {
    const css = read(`src/styles/${file}.css`);
    for (const selector of selectors) {
      const rule = css.match(new RegExp(`(?:^|\\n)\\${selector} \\{([^}]*)\\}`))?.[1];
      assert.ok(rule, selector);
      assert.doesNotMatch(rule, /accent|primary/, selector);
    }
  }
});
