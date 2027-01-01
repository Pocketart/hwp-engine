/**
 * The keys of Hancom's program, from the table of keys in its help.
 *
 * On a Mac, Control and Command are different keys: Control+Shift+C centres the text, and Command+Shift+C copies it without its format.
 * Thus a key for the Mac names its exact modifiers. `shortcut-map.ts` has the keys that work on each computer.
 */
import { detectPlatformKind, type PlatformKind } from '../engine/navigation-keymap.ts';

type KeyInput = Pick<KeyboardEvent, 'key' | 'code' | 'ctrlKey' | 'metaKey' | 'shiftKey' | 'altKey'>;

/** Modifiers in the order of Apple, then the key. If two commands have one key, the first one that can run gets it. */
export const MAC_KEYS: readonly (readonly [key: string, command: string])[] = [
  ['⌥⌘T', 'view:toolbox-basic'], ['⌥⌘I', 'view:panel-page'], ['⌃⌘F', 'view:full-screen'],
  ['⌥⌘V', 'edit:paste-special'], ['⌥⇧⌘V', 'edit:paste-match'],
  ['⌃Y', 'edit:delete-line'], ['⌃T', 'edit:delete-word'],
  ['⇧⌘H', 'edit:find-replace'], ['⌘G', 'edit:find-again'], ['⇧⌘G', 'edit:find-previous'],
  ['⌘F10', 'insert:symbols'], ['⌘K', 'insert:hyperlink'],
  ['⌘L', 'format:char-shape'], ['⇧⌘E', 'format:font-size-increase'], ['⇧⌘R', 'format:font-size-decrease'],
  ['⇧⌘K', 'format:char-ratio-increase'], ['⇧⌘J', 'format:char-ratio-decrease'],
  ['⌃⌘P', 'format:superscript'], ['⌃⌘S', 'format:subscript'], ['⌃⌘C', 'format:clear'],
  ['⌃⇧M', 'format:align-justify'], ['⌃⇧L', 'format:align-left'], ['⌃⇧R', 'format:align-right'],
  ['⌃⇧C', 'format:align-center'], ['⌃⇧T', 'format:align-distribute'],
  ['⌃⇧W', 'format:line-spacing-increase'], ['⌃⇧Q', 'format:line-spacing-decrease'],
  ['⌃⇧I', 'format:toggle-numbering'], ['⌃⇧⌫', 'format:toggle-bullet'],
  ['⌃-', 'format:level-increase'], ['⌃+', 'format:level-decrease'], ['⌃⇧+', 'format:level-decrease'],
  ['⌃Enter', 'table:insert-row-below'], ['⌃Enter', 'page:break'], ['⌃⇧Enter', 'page:column-break'], ['⌃⌥Enter', 'page:col-settings'],
  ['⌃I', 'table:insert-row-col'], ['⌃D', 'table:delete-row-col'], ['⌃I', 'format:toggle-outline'],
  ['⌃⇧H', 'table:row-sum'], ['⌃⇧V', 'table:column-sum'], ['⌃⇧J', 'table:row-average'],
  ['⌃⇧B', 'table:column-average'], ['⌃⇧K', 'table:row-product'], ['⌃⇧N', 'table:column-product'],
  ['⌃⇧A', 'table:block-avg'], ['⌃⇧P', 'table:block-product'],
  ['⇧⌘?', 'help:shortcuts'],
];

/** Keys without Control, Command or Option, for a selected object. While none is selected, they are letters. */
export const OBJECT_KEYS: readonly (readonly [key: string, command: string])[] = [
  ['P', 'format:object-properties'], ['G', 'insert:group-shapes'], ['U', 'insert:ungroup-shapes'],
  ['⇧PageUp', 'insert:arrange-front'], ['⇧PageDown', 'insert:arrange-back'],
];

/** The letters for the selected cells. */
export const CELL_KEYS: Readonly<Record<string, string>> = {
  s: 'table:cell-split', m: 'table:cell-merge', h: 'table:cell-height-equal', w: 'table:cell-width-equal',
  l: 'table:border-each', c: 'table:background-each', b: 'table:border-one', f: 'table:background-one',
};

const NEW: Readonly<Record<string, string>> = {
  t: 'table:create', a: 'table:split', z: 'table:attach', f: 'table:formula',
  i: 'insert:image', b: 'insert:textbox', l: 'insert:para-band', m: 'insert:equation', c: 'insert:caption-bottom',
  n: 'insert:footnote', e: 'insert:endnote', k: 'field:edit',
  h: 'page:header-footer', p: 'page:page-number', s: 'page:hide', g: 'page:section-settings',
};

/**
 * Keys of two strokes: the first letter with Control, then the second letter alone.
 * On Windows a browser keeps Ctrl+N for itself, thus Ctrl+M has the letters of Ctrl+N there.
 */
export const CHORD_KEYS: Readonly<Record<string, Readonly<Record<string, string>>>> = {
  n: NEW,
  m: NEW,
  k: { h: 'insert:hyperlink', b: 'insert:bookmark', n: 'format:para-num-shape', e: 'insert:field', d: 'insert:date-text', c: 'insert:date-code' },
  g: { c: 'view:ctrl-mark', t: 'view:para-mark', p: 'view:zoom-fit-page', w: 'view:zoom-fit-width', q: 'view:zoom-100', z: 'view:full-screen' },
  q: { i: 'file:document-info', f: 'edit:find', a: 'edit:find-replace', l: 'edit:find-previous' },
  /** With Alt instead of Control. */
  v: { t: 'view:border-transparent' },
};

/** The letter of the key, also while a Korean keyboard gives another sign or none. */
export function letterOf(e: Pick<KeyInput, 'key' | 'code'>): string {
  const key = e.key.toLowerCase();
  if (/^[a-z]$/.test(key)) return key;
  return /^Key[A-Z]$/.test(e.code ?? '') ? e.code.slice(3).toLowerCase() : '';
}

/** The number of a style from 1 to 10, for Control+1 to Control+0. On Windows a browser keeps these keys, thus Alt is there too. */
export function styleNumber(e: KeyInput, platform: PlatformKind = detectPlatformKind()): number | null {
  if (!e.ctrlKey || e.metaKey || e.shiftKey || e.altKey !== (platform !== 'mac')) return null;
  const digit = /^Digit(\d)$/.exec(e.code ?? '')?.[1];
  return digit === undefined ? null : Number(digit) || 10;
}

/** The key of a style, as a text. `place` counts from 1. */
export const styleKey = (place: number, platform: PlatformKind = detectPlatformKind()): string =>
  (place > 10 ? '' : `${platform === 'mac' ? '⌃' : 'Ctrl+Alt+'}${place % 10}`);

/** The keys of the first ten styles, as a text for the list of keys. */
export const styleKeys = (platform: PlatformKind = detectPlatformKind()): string => (platform === 'mac' ? '⌃1 – ⌃0' : 'Ctrl+Alt+1 – 0');

/** The first stroke of a key of two strokes, or null. On a Mac only Control starts one, because Command has its own functions. */
export function chordStart(e: KeyInput, platform: PlatformKind = detectPlatformKind()): string | null {
  if (e.shiftKey) return null;
  const letter = letterOf(e);
  if (e.altKey) return letter === 'v' && !e.ctrlKey && !e.metaKey ? 'v' : null;
  if (!e.ctrlKey || (platform === 'mac' && e.metaKey)) return null;
  return letter !== 'v' && Object.hasOwn(CHORD_KEYS, letter) ? letter : null;
}

/** The command of the second stroke, or undefined. A person can still hold Control down. */
export function chordCommand(first: string, e: KeyInput): string | undefined {
  return e.metaKey || e.altKey ? undefined : CHORD_KEYS[first]?.[letterOf(e)];
}

const NAMES: Readonly<Record<string, readonly string[]>> = {
  '⌫': ['Backspace', 'Delete'], '+': ['+', '='], '-': ['-', '_'], '?': ['?', '/'],
};

/** Does the event have the key that the text names, for example `⌃⇧C`? */
export function isMacKey(text: string, e: KeyInput): boolean {
  const [, modifiers, key] = /^([⌃⌥⇧⌘]*)(.+)$/u.exec(text)!;
  const pressed = `${e.ctrlKey ? '⌃' : ''}${e.altKey ? '⌥' : ''}${e.shiftKey ? '⇧' : ''}${e.metaKey ? '⌘' : ''}`;
  if (pressed !== modifiers) return false;
  if (/^[A-Z]$/.test(key)) return letterOf(e) === key.toLowerCase();
  return (NAMES[key] ?? [key]).includes(e.key);
}

/** The key that a menu shows: the key of Hancom's program on this computer, or the key that the command names. */
export function keyLabel(command: string, own?: string, platform: PlatformKind = detectPlatformKind()): string | undefined {
  const mac = platform === 'mac';
  if (!mac && own) return own;
  const chord = Object.keys(CHORD_KEYS).filter((first) => first !== 'v' && first !== (mac ? 'm' : 'n'))
    .flatMap((first) => Object.keys(CHORD_KEYS[first]).filter((second) => CHORD_KEYS[first][second] === command)
      .map((second) => `${mac ? '⌃' : 'Ctrl+'}${first.toUpperCase()},${second.toUpperCase()}`))[0];
  const single = mac ? MAC_KEYS.find(([key, id]) => id === command && key !== '⌘K')?.[0] : undefined;
  // `own` with a single stroke, for example Ctrl+F, is the first key of a command that also has two strokes.
  return single ?? (own && !own.includes(',') ? own : undefined) ?? chord ?? own;
}
