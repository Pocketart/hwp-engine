/**
 * Puts the texts of the current language into the static markup: the elements with a `data-i18n*` attribute.
 *
 * The markup has Korean texts of its own, so that the first paint shows Korean before a script runs.
 */

import { getEffectiveLocale, t } from './core.ts';

/** 텍스트 내용을 바꾸는 속성. */
const TEXT_ATTR = 'data-i18n';

/** `<br>` 로 나뉜 여러 줄 라벨을 바꾸는 속성. 값의 줄바꿈이 `<br>` 이 된다. */
const LINES_ATTR = 'data-i18n-lines';

/** 속성값을 바꾸는 속성 목록: `data-i18n-title` → `title`. */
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
 * 요소가 **직접** 가진 텍스트만 바꾼다.
 *
 * `textContent` 로 덮으면 아이콘 span 이나 단축키 표시 같은 자식 요소가 사라진다.
 * 자식이 있으면 첫 번째 의미 있는 텍스트 노드만 갈아 끼우고 나머지 직계 텍스트는 비운다.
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

/** 줄바꿈이 든 값을 텍스트 노드와 `<br>` 로 재구성한다. innerHTML 을 쓰지 않는다. */
function setLines(el: HTMLElement, value: string): void {
  const lines = value.split('\n');
  el.textContent = '';
  lines.forEach((line, index) => {
    if (index > 0) el.appendChild(el.ownerDocument.createElement('br'));
    el.appendChild(el.ownerDocument.createTextNode(line));
  });
}

/**
 * `<html lang>` 을 화면에 실제로 나타나는 언어에 맞춘다.
 * 접근성 도구와 글꼴 선택이 이 값을 믿으므로, 번역이 없는 로케일을 적지 않는다.
 */
export function syncDocumentLang(): void {
  if (typeof document === 'undefined') return;
  document.documentElement.lang = getEffectiveLocale();
}
