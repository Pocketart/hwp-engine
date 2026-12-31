/**
 * Puts the texts of the current language into the static markup: the elements with a `data-i18n*` attribute.
 *
 * The markup has Korean texts of its own, so that the first paint shows Korean before a script runs.
 */

import { getLocale, t } from './core.ts';
import { directionOf } from './languages.ts';

/** The attribute with the key of the text of an element. */
const TEXT_ATTR = 'data-i18n';

/** The attribute with the key of a text of several lines. Each new line becomes a `<br>`. */
const LINES_ATTR = 'data-i18n-lines';

/** The attributes that can have a text: `data-i18n-title` has the key for `title`. */
const ATTR_TARGETS = ['title', 'placeholder', 'aria-label', 'value'] as const;

const SELECTOR = [TEXT_ATTR, LINES_ATTR, ...ATTR_TARGETS.map((name) => `${TEXT_ATTR}-${name}`)]
  .map((name) => `[${name}]`)
  .join(',');

/** The elements that have their text already. After that, their text belongs to the program. */
const translated = new WeakSet<Element>();

/**
 * Puts the texts of the current language into all elements below a root.
 *
 * Each element gets its text only one time. The program can then write its state there, for example
 * the section `2 / 3` in the status bar, and a second call does not replace it.
 */
export function applyI18nToDom(root: ParentNode = document): void {
  for (const el of root.querySelectorAll<HTMLElement>(SELECTOR)) {
    applyI18nToElement(el);
  }
  syncDocumentLang();
}

/** Puts the texts of the current language into one element, for an element that a script makes. */
export function applyI18nToElement(el: HTMLElement): void {
  if (translated.has(el)) return;
  translated.add(el);

  const textKey = el.getAttribute(TEXT_ATTR);
  if (textKey) setOwnText(el, t(textKey));

  const linesKey = el.getAttribute(LINES_ATTR);
  if (linesKey) setLines(el, t(linesKey));

  for (const name of ATTR_TARGETS) {
    const key = el.getAttribute(`${TEXT_ATTR}-${name}`);
    if (key) el.setAttribute(name, t(key));
  }
}

/**
 * Changes only the text of the element itself, and keeps its other elements, for example an icon or a shortcut.
 * The first text node gets the text. The other text nodes become empty.
 */
function setOwnText(el: HTMLElement, value: string): void {
  const TEXT_NODE = 3;
  const texts: Text[] = [];
  for (const node of Array.from(el.childNodes)) {
    if (node.nodeType === TEXT_NODE) texts.push(node as Text);
  }
  const meaningful = texts.filter((node) => (node.nodeValue ?? '').trim() !== '');
  if (meaningful.length === 0) {
    el.appendChild(el.ownerDocument.createTextNode(value));
    return;
  }
  meaningful[0].nodeValue = value;
  for (const extra of meaningful.slice(1)) extra.nodeValue = '';
}

/** Writes the lines as text nodes with a `<br>` between them. */
function setLines(el: HTMLElement, value: string): void {
  const lines = value.split('\n');
  el.textContent = '';
  lines.forEach((line, index) => {
    if (index > 0) el.appendChild(el.ownerDocument.createElement('br'));
    el.appendChild(el.ownerDocument.createTextNode(line));
  });
}

/**
 * Tells the browser the language and the direction of the interface. Screen readers and the choice of a font use them.
 * `styles/direction.css` keeps the page of the document from left to right.
 */
export function syncDocumentLang(): void {
  if (typeof document === 'undefined') return;
  const root = document.documentElement;
  root.lang = getLocale();
  root.dir = directionOf(getLocale());
  root.removeAttribute('data-texts');
}
