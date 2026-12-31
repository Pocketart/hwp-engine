/** The tabs 쪽 and 책갈피 of the panel at the left. The tab 개요 is in outline-panel.ts. */
import type { BookmarkInfo, PageInfo } from '@/core/types';
import { readingKey } from './direction.ts';
import { make } from './panel-controls.ts';
import { t } from '../i18n/index.ts';

export interface NavigationTab {
  open(): void;
  close(): void;
  /** The document has other content now. */
  changed(): void;
  /** Another page is on the screen (from 0). */
  page(now: number): void;
}

export interface PagesHost {
  /** The pages of the document. It is empty while no document is open. */
  pages(): PageInfo[];
  render(page: number, canvas: HTMLCanvasElement, scale: number): void;
  goToPage(page: number): void;
}

const THUMBNAIL_WIDTH = 104;
/** Pages this near to the visible ones are drawn before a person comes to them. */
const DRAW_AHEAD = '320px';
/** After an edit, the visible pages change when the person stops. */
const PAUSE_MS = 900;

/** Small pictures of all pages. Only those that are on the screen are drawn, one at a time, so that typing stays fast. */
export function pagesTab(root: HTMLElement, host: PagesHost): NavigationTab {
  const list = make('ol', 'ol-pages');
  root.append(list);
  let visible = false;
  let stale = true;
  let now = 0;
  let timer: number | undefined;
  let drawing = 0;
  const near = new Set<HTMLElement>();
  const waiting = new Set<HTMLElement>();

  const drawNext = (): void => {
    drawing = 0;
    const [item] = waiting;
    if (!visible || !item) return;
    waiting.delete(item);
    const canvas = make('canvas');
    try {
      const sheet = item.querySelector<HTMLElement>('.ol-sheet')!;
      const width = Number(item.dataset.width);
      host.render(Number(item.dataset.page), canvas, (THUMBNAIL_WIDTH * Math.min(2, window.devicePixelRatio)) / width);
      canvas.removeAttribute('style');
      sheet.replaceChildren(canvas);
    } catch (error) { console.warn('[pages]', error); }
    if (waiting.size > 0) drawing = window.setTimeout(drawNext);
  };
  const draw = (items: Iterable<HTMLElement>): void => {
    for (const item of items) waiting.add(item);
    if (visible && drawing === 0) drawing = window.setTimeout(drawNext);
  };
  const observer = new IntersectionObserver((entries) => {
    const added: HTMLElement[] = [];
    for (const { target, isIntersecting } of entries) {
      const item = target as HTMLElement;
      if (isIntersecting) { near.add(item); added.push(item); continue; }
      near.delete(item);
      waiting.delete(item);
      item.querySelector('.ol-sheet')?.replaceChildren();
    }
    draw(added);
  }, { root, rootMargin: DRAW_AHEAD });

  const mark = (): void => {
    list.querySelector('[aria-current]')?.removeAttribute('aria-current');
    const item = list.children[now];
    item?.querySelector('button')?.setAttribute('aria-current', 'page');
    if (visible && !root.matches(':hover') && !root.contains(document.activeElement)) item?.scrollIntoView({ block: 'nearest' });
  };

  let shown = '';
  const read = (): void => {
    window.clearTimeout(timer);
    stale = false;
    const pages = host.pages();
    const next = JSON.stringify(pages.map(({ width, height, pageNumber }) => [width, height, pageNumber]));
    if (next !== shown) {
      shown = next;
      observer.disconnect();
      near.clear();
      waiting.clear();
      list.replaceChildren(...pages.map(({ width, height, pageNumber }, index) => {
        const item = make('li');
        item.dataset.page = String(index);
        item.dataset.width = String(width);
        const button = make('button', 'ol-page-button');
        button.type = 'button';
        const sheet = make('span', 'ol-sheet');
        sheet.style.aspectRatio = `${width} / ${height}`;
        const number = pageNumber || index + 1;
        button.setAttribute('aria-label', t('ui.pages.page', { p1: number }));
        button.append(sheet, make('span', 'ol-page-number', String(number)));
        item.append(button);
        return item;
      }));
      for (const item of list.children) observer.observe(item);
    } else draw(near);
    mark();
  };

  list.addEventListener('click', (event) => {
    const item = (event.target as Element).closest<HTMLElement>('li');
    if (item) host.goToPage(Number(item.dataset.page));
  });
  list.addEventListener('keydown', (event) => {
    const step = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: 2, ArrowUp: -2 }[readingKey(event.key)];
    const at = [...list.children].indexOf((event.target as Element).closest('li')!);
    const to = event.key === 'Home' ? 0 : event.key === 'End' ? list.children.length - 1 : step && at + step;
    if (to === undefined) return;
    event.preventDefault();
    list.children[Math.max(0, Math.min(list.children.length - 1, to))]?.querySelector('button')?.focus();
  });

  return {
    open: () => { visible = true; if (stale) read(); else { draw(near); mark(); } },
    close: () => { visible = false; },
    changed: () => {
      stale = true;
      window.clearTimeout(timer);
      if (visible) timer = window.setTimeout(read, PAUSE_MS);
    },
    page: (page) => { now = page; if (visible) mark(); },
  };
}

export interface BookmarksHost {
  bookmarks(): BookmarkInfo[];
  /** The number that the document prints on the page of a paragraph. */
  pageNumberOf(section: number, paragraph: number): number | null;
  goTo(bookmark: BookmarkInfo): void;
  /** Opens the dialog 책갈피. */
  edit(): void;
}

export function bookmarksTab(root: HTMLElement, host: BookmarksHost): NavigationTab {
  const list = make('ul', 'ol-list');
  const note = make('p', 'ol-note', t('ui.bookmarks.none'));
  const edit = make('button', 'sp-button', t('ui.bookmarks.edit'));
  edit.type = 'button';
  edit.addEventListener('click', () => host.edit());
  root.append(list, note, edit);
  let visible = false;
  let shown = '';
  let bookmarks: BookmarkInfo[] = [];
  let timer: number | undefined;

  const read = (): void => {
    window.clearTimeout(timer);
    bookmarks = host.bookmarks().sort((a, b) => a.sec - b.sec || a.para - b.para || a.charPos - b.charPos);
    note.hidden = bookmarks.length > 0;
    const rows = bookmarks.map((one) => [one.name, String(host.pageNumberOf(one.sec, one.para) ?? '')] as const);
    const next = JSON.stringify(rows);
    if (next === shown) return;
    shown = next;
    list.replaceChildren(...rows.map(([name, page]) => {
      const row = make('li', 'ol-row');
      row.style.setProperty('--level', '0');
      const button = make('button', 'ol-item');
      button.type = 'button';
      button.append(make('span', 'ol-text', name), make('span', 'ol-page', page));
      row.append(button);
      return row;
    }));
  };
  list.addEventListener('click', (event) => {
    const row = (event.target as Element).closest('li');
    if (row) host.goTo(bookmarks[[...list.children].indexOf(row)]);
  });
  return {
    open: () => { visible = true; read(); },
    close: () => { visible = false; window.clearTimeout(timer); },
    changed: () => { if (visible) { window.clearTimeout(timer); timer = window.setTimeout(read, PAUSE_MS); } },
    page: () => {},
  };
}
