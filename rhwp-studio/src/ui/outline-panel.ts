/**
 * The panel at the left with the headings, the pages and the bookmarks of the document (index.html #outline-panel).
 *
 * In a wide window it is beside the document, and the browser remembers if it is open. In a small window it is over the
 * document, starts closed, and goes away after a choice. `data-outline` of the root element opens it (theme-init.js).
 *
 * The panel reads the document again after a pause in the edits, never at each letter.
 */
import type { EventBus } from '@/core/event-bus';
import { headingAt, lastPlace, outlineRows, readOutline, type Heading, type OutlineSource } from '../view/document-outline.ts';
import { bookmarksTab, pagesTab, type BookmarksHost, type NavigationTab, type PagesHost } from './navigation-tabs.ts';
import { t } from '../i18n/index.ts';
import { readingKey } from './direction.ts';

const STORAGE_KEY = 'rhwp-outline';
/** The same width is in theme-init.js and outline-panel.css. */
const WIDE_WINDOW = '(min-width: 1100px)';
const PAUSE_MS = 700;

export interface OutlinePanelHost {
  eventBus: EventBus;
  /** Null while no document is open. */
  source(): OutlineSource | null;
  /** The paragraph of the caret, and the page that is on the screen (from 0). */
  caret(): { sectionIndex: number; paragraphIndex: number; parentParaIndex?: number } | null;
  pageOf(section: number, paragraph: number): number | null;
  /** The number that the document prints on a page (from 0). The status bar shows the same one. */
  pageNumber(page: number): number;
  jump(heading: Heading): void;
  focusText(): void;
  pages: PagesHost;
  bookmarks: BookmarksHost;
}

type TabName = 'headings' | 'pages' | 'bookmarks';

export function initOutlinePanel(host: OutlinePanelHost): void {
  const root = document.documentElement;
  const panel = document.getElementById('outline-panel')!;
  const list = document.getElementById('outline-list')!;
  const note = document.getElementById('outline-note')!;
  const switches = [...document.querySelectorAll<HTMLElement>('[data-cmd="view:outline"]')];
  const wide = window.matchMedia(WIDE_WINDOW);
  const choice = new Map<string, boolean>();

  let headings: Heading[] = [];
  let found = false;
  let shown = '';
  let page = 0;
  let timer: number | undefined;
  let frame = 0;
  let stale = true;

  const isOpen = (): boolean => root.dataset.outline === 'open';
  let tab: TabName = 'headings';
  const tabButtons = [...panel.querySelectorAll<HTMLElement>('.ol-tab')];
  const others: Partial<Record<TabName, NavigationTab>> = {
    pages: pagesTab(document.getElementById('ol-pages')!, host.pages),
    bookmarks: bookmarksTab(document.getElementById('ol-bookmarks')!, host.bookmarks),
  };
  const headingsShown = (): boolean => isOpen() && tab === 'headings';

  const select = (chosen: TabName): void => {
    others[tab]?.close();
    tab = chosen;
    for (const element of tabButtons) {
      const on = element.dataset.tab === tab;
      element.setAttribute('aria-selected', String(on));
      element.tabIndex = on ? 0 : -1;
      document.getElementById(`ol-${element.dataset.tab}`)!.hidden = !on;
    }
    if (!isOpen()) return;
    if (tab === 'headings') { if (stale) read(); else mark(); } else others[tab]!.open();
  };

  const show = (open: boolean): void => {
    root.dataset.outline = open ? 'open' : 'closed';
    for (const element of switches) {
      element.classList.toggle('active', open);
      element.setAttribute(element.getAttribute('role') === 'menuitemcheckbox' ? 'aria-checked' : 'aria-expanded', String(open));
    }
    if (open) select(tab);
    else others[tab]?.close();
  };

  const saved = (): boolean => {
    try { return localStorage.getItem(STORAGE_KEY) !== 'closed'; } catch { return true; }
  };

  /** Without a tab, the panel opens or closes. With one, it closes only if this tab is on the screen. */
  const toggle = (chosen?: TabName): void => {
    const open = !isOpen() || (chosen !== undefined && chosen !== tab);
    if (chosen) select(chosen);
    if (open && isOpen()) return;
    if (wide.matches) {
      try { localStorage.setItem(STORAGE_KEY, open ? 'open' : 'closed'); } catch { /* The panel works without it. */ }
    }
    const hadFocus = panel.contains(document.activeElement);
    show(open);
    if (open && !wide.matches) (list.querySelector<HTMLElement>('.ol-item') ?? panel.querySelector('button'))?.focus();
    if (!open && hadFocus) host.focusText();
  };

  /** Reads the headings. A long document gives the browser a longer pause. */
  const read = (): void => {
    window.clearTimeout(timer);
    const source = host.source();
    if (!source) return;
    stale = false;
    try {
      ({ headings, found } = readOutline(source));
    } catch (error) {
      // An edit can be in progress. The next change reads again.
      console.warn('[outline]', error);
      return;
    }
    draw();
  };

  const later = (pause: number): void => {
    stale = true;
    window.clearTimeout(timer);
    if (headingsShown()) timer = window.setTimeout(read, pause);
  };

  const button = (className: string, label: string): HTMLButtonElement => {
    const element = document.createElement('button');
    element.type = 'button';
    element.className = className;
    if (label) element.setAttribute('aria-label', label);
    return element;
  };

  const draw = (): void => {
    const rows = outlineRows(headings, choice);
    const next = JSON.stringify(rows);
    note.textContent = headings.length === 0 ? t('ui.outline.empty') : found ? t('ui.outline.found') : '';
    note.classList.toggle('ol-empty', headings.length === 0);
    if (next === shown) return mark();
    shown = next;
    const numbers = new Map<number, number>();
    const numberOf = (heading: Heading): string => {
      if (!numbers.has(heading.page)) numbers.set(heading.page, host.pageNumber(heading.page - 1));
      return String(numbers.get(heading.page));
    };

    const focused = list.contains(document.activeElement) ? (document.activeElement as HTMLElement).closest<HTMLElement>('li')?.dataset.key : undefined;
    list.replaceChildren(...rows.map(({ heading, index, key, hasChildren, open }) => {
      const line = document.createElement('li');
      line.className = 'ol-row';
      line.dataset.key = key;
      line.dataset.index = String(index);
      line.style.setProperty('--level', String(Math.min(heading.level, 6) - 1));
      if (hasChildren) {
        const fold = button('ol-fold', t(open ? 'ui.outline.fold' : 'ui.outline.unfold', { p1: heading.title || heading.number }));
        fold.setAttribute('aria-expanded', String(open));
        fold.tabIndex = -1;
        line.append(fold);
      }
      const item = button('ol-item', '');
      const text = document.createElement('span');
      text.className = 'ol-text';
      text.textContent = [heading.number, heading.title].filter(Boolean).join(' ');
      item.title = text.textContent;
      item.append(text);
      if (heading.page > 0) {
        const place = document.createElement('span');
        place.className = 'ol-page';
        place.textContent = numberOf(heading);
        item.append(place);
      }
      line.append(item);
      return line;
    }));
    mark();
    if (focused !== undefined) [...list.children].find((line) => (line as HTMLElement).dataset.key === focused)?.querySelector<HTMLElement>('.ol-item')?.focus();
  };

  /** Shows which heading the reader is at: that of the caret, or that of the page if the caret is not on it. */
  const mark = (): void => {
    if (!headingsShown() || headings.length === 0) return;
    const caret = host.caret();
    let at = -1;
    if (caret) {
      const paragraph = caret.parentParaIndex ?? caret.paragraphIndex;
      const caretPage = host.pageOf(caret.sectionIndex, paragraph);
      at = caretPage === null || Math.abs(caretPage - page) <= 1
        ? headingAt(headings, caret.sectionIndex, paragraph)
        : lastPlace(headings, (heading) => heading.page <= page + 1);
    }
    // A closed heading stands for all headings in it.
    const lines = [...list.children] as HTMLElement[];
    const current = lines[lastPlace(lines, (line) => Number(line.dataset.index) <= at)];
    for (const line of lines) {
      const item = line.querySelector('.ol-item')!;
      if (line === current) item.setAttribute('aria-current', 'true');
      else item.removeAttribute('aria-current');
    }
    if (current && !panel.matches(':hover') && !panel.contains(document.activeElement)) current.scrollIntoView({ block: 'nearest' });
  };

  const markSoon = (): void => {
    if (frame === 0 && headingsShown()) frame = requestAnimationFrame(() => { frame = 0; mark(); });
  };

  const fold = (line: HTMLElement, open: boolean): void => {
    if (!line.querySelector('.ol-fold')) return;
    choice.set(line.dataset.key!, open);
    draw();
  };

  // The panel must not take the selection from the text before a choice.
  panel.addEventListener('mousedown', (event) => event.preventDefault());
  panel.addEventListener('click', (event) => {
    const target = event.target as Element;
    if (target.closest('[data-cmd="view:outline"]')) toggle();
    const chosen = target.closest<HTMLElement>('.ol-tab')?.dataset.tab;
    if (chosen) select(chosen as TabName);
    if (!wide.matches && target.closest('.ol-page-button, #ol-bookmarks .ol-item')) show(false);
    const line = target.closest<HTMLElement>('#outline-list > .ol-row');
    if (!line) return;
    if (target.closest('.ol-fold')) {
      fold(line, target.closest('.ol-fold')!.getAttribute('aria-expanded') !== 'true');
      return;
    }
    const heading = headings[Number(line.dataset.index)];
    if (!wide.matches) show(false);
    host.jump(heading);
    mark();
  });
  panel.addEventListener('keydown', (event) => {
    if (event.key === 'Escape') {
      event.preventDefault();
      if (!wide.matches) show(false);
      host.focusText();
      return;
    }
    const at = tabButtons.indexOf(event.target as HTMLElement);
    const key = readingKey(event.key);
    const step = key === 'ArrowRight' ? 1 : key === 'ArrowLeft' ? -1 : 0;
    if (at >= 0 && step !== 0) {
      event.preventDefault();
      const next = tabButtons[(at + step + tabButtons.length) % tabButtons.length];
      select(next.dataset.tab as TabName);
      next.focus();
      return;
    }
    const line = (event.target as Element).closest<HTMLElement>('#outline-list > .ol-row');
    if (!line || event.altKey || event.ctrlKey || event.metaKey) return;
    const items = [...list.querySelectorAll<HTMLElement>('.ol-item')];
    const from = items.indexOf(line.querySelector('.ol-item')!);
    const to = { ArrowDown: from + 1, ArrowUp: from - 1, Home: 0, End: items.length - 1 }[event.key];
    if (to !== undefined) items[Math.max(0, Math.min(items.length - 1, to))].focus();
    else if (readingKey(event.key) === 'ArrowRight') fold(line, true);
    else if (readingKey(event.key) === 'ArrowLeft') fold(line, false);
    else return;
    event.preventDefault();
  });
  document.addEventListener('pointerdown', (event) => {
    if (wide.matches || !isOpen()) return;
    const target = event.target as Element;
    if (!panel.contains(target) && !target.closest('[data-cmd="view:outline"]')) show(false);
  }, true);

  const changed = (pause: number): void => { later(pause); others.pages!.changed(); others.bookmarks!.changed(); };
  host.eventBus.on('outline-toggle', (chosen) => toggle(chosen as TabName | undefined));
  for (const name of ['document-changed', 'history-jumped']) host.eventBus.on(name, () => changed(PAUSE_MS));
  host.eventBus.on('document-swapped', () => { choice.clear(); changed(50); });
  host.eventBus.on('document-view-loaded', () => changed(50));
  host.eventBus.on('cursor-rect-updated', markSoon);
  host.eventBus.on('current-page-changed', (now) => { page = now as number; markSoon(); others.pages!.page(page); });
  wide.addEventListener('change', () => show(wide.matches && saved()));
  show(wide.matches && saved());
}
