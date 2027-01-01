import { t } from '../i18n/index.ts';

export type PlatformKind = 'mac' | 'other';

export type NavigationAction =
  | 'wordBackward'
  | 'wordForward'
  | 'lineStart'
  | 'lineEnd'
  | 'paragraphBackward'
  | 'paragraphForward';

export interface NavigationKeyInput {
  key?: string;
  code?: string;
  shiftKey: boolean;
  ctrlKey: boolean;
  metaKey: boolean;
  altKey: boolean;
}

export type CellSelectionArrowAction = 'resize' | 'navigate';

/**
 * Resolve arrow ownership while F5 cell selection is active.
 *
 * Only Ctrl/Command resize maps to persisted table geometry. Alt/Shift arrows
 * remain ordinary cell navigation so unsupported local geometry never swallows
 * the user's input before the navigation owner can handle it.
 */
export function getCellSelectionArrowAction(
  input: NavigationKeyInput,
): CellSelectionArrowAction | null {
  const isArrow = input.key === 'ArrowUp'
    || input.key === 'ArrowDown'
    || input.key === 'ArrowLeft'
    || input.key === 'ArrowRight';
  if (!isArrow) return null;
  return input.ctrlKey || input.metaKey ? 'resize' : 'navigate';
}

interface PlatformInfo {
  platform?: string;
  userAgent?: string;
  maxTouchPoints?: number;
  userAgentData?: {
    platform?: string;
  };
}

type NavigationTestGlobal = typeof globalThis & {
  __rhwpTestPlatformKind?: PlatformKind;
};

function testPlatformOverride(): PlatformKind | null {
  const value = (globalThis as NavigationTestGlobal).__rhwpTestPlatformKind;
  return value === 'mac' || value === 'other' ? value : null;
}

export function detectPlatformKind(nav?: PlatformInfo): PlatformKind {
  const override = testPlatformOverride();
  if (override) return override;

  const source = (nav ?? (typeof navigator === 'undefined' ? undefined : navigator)) as PlatformInfo | undefined;
  const platform = source?.userAgentData?.platform || source?.platform || '';
  const userAgent = source?.userAgent || '';

  if (/mac|iphone|ipad|ipod/i.test(platform)) return 'mac';
  if (/mac os x|iphone|ipad|ipod/i.test(userAgent)) return 'mac';
  return 'other';
}

function navigationKey(input: NavigationKeyInput): string {
  const key = input.key || '';
  if (key === 'ArrowLeft' || key === 'ArrowRight' || key === 'ArrowUp' || key === 'ArrowDown' ||
      key === 'Home' || key === 'End') {
    return key;
  }
  return input.code || key;
}

export function getNavigationAction(
  input: NavigationKeyInput,
  platform: PlatformKind = detectPlatformKind(),
): NavigationAction | null {
  const key = navigationKey(input);
  const hasOnlyShift = !input.ctrlKey && !input.metaKey && !input.altKey;

  if (hasOnlyShift) {
    if (key === 'Home') return 'lineStart';
    if (key === 'End') return 'lineEnd';
    return null;
  }

  if (platform === 'mac') {
    if (input.altKey && !input.ctrlKey && !input.metaKey) {
      if (key === 'ArrowLeft') return 'wordBackward';
      if (key === 'ArrowRight') return 'wordForward';
    }
    if (input.metaKey && !input.ctrlKey && !input.altKey) {
      if (key === 'ArrowLeft') return 'lineStart';
      if (key === 'ArrowRight') return 'lineEnd';
    }
    return null;
  }

  if (input.ctrlKey && !input.metaKey && !input.altKey) {
    if (key === 'ArrowLeft') return 'wordBackward';
    if (key === 'ArrowRight') return 'wordForward';
    if (key === 'ArrowUp') return 'paragraphBackward';
    if (key === 'ArrowDown') return 'paragraphForward';
  }

  return null;
}

export function shouldSuppressUnmappedNavigation(
  input: NavigationKeyInput,
  platform: PlatformKind = detectPlatformKind(),
): boolean {
  const key = navigationKey(input);
  return platform === 'other' &&
    input.altKey &&
    !input.ctrlKey &&
    !input.metaKey &&
    (key === 'ArrowLeft' || key === 'ArrowRight');
}

const MAC_SIGNS = { Ctrl: '⌘', Alt: '⌥', Shift: '⇧' } as const;
/** The keys with a name of their own on a German, a French or a Spanish keyboard: Strg, Maj, Supr. */
const KEY_NAMES = /(?<![A-Za-z])(Ctrl|Shift|Alt|Enter|Delete|Insert|PageUp|PageDown)(?![A-Za-z])/g;

/**
 * The keys of a command as the user sees them: with the names on the keyboard of the language, and with the signs of a Mac there.
 * The code always has the English names. A text of a catalog can have the names of its language already.
 */
export function formatShortcutLabel(
  label: string,
  platform: PlatformKind = detectPlatformKind(),
): string {
  const own = (keys: string): string => keys.replace(KEY_NAMES, (name) => t(`key.${name}`));
  if (platform !== 'mac') return own(label);
  // The key Delete of a Mac erases to the left. With fn it erases to the right, as on other keyboards.
  if (label === 'Alt+Delete') return own('⌥+fn+Delete');
  let keys = label;
  for (const [name, sign] of Object.entries(MAC_SIGNS)) keys = keys.replaceAll(`${name}+`, sign).replaceAll(`${t(`key.${name}`)}+`, sign);
  return own(keys);
}
