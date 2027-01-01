/**
 * A small button at the table of contents with the caret, as in Google Docs: it makes the lines and the page numbers
 * correct again. Hancom's program has it only in the menu of the right button: 차례 새로 고침.
 */
import type { EventBus } from '@/core/event-bus';
import type { TableOfContentsInfo } from '@/core/contents';
import type { DocumentPosition } from '@/core/types';
import type { WasmBridge } from '@/core/wasm-bridge';
import type { CanvasView } from '@/view/canvas-view';
import { contentsAt } from '../core/contents-place.ts';
import { changedOnlyLetters } from '../engine/input-edit-invalidation.ts';
import { make } from './panel-controls.ts';
import { t } from '../i18n/index.ts';

const SPACE = 8;
const AFTER_TYPING_MS = 400;
interface Point { pageIndex: number; x: number; y: number }

export interface ContentsButtonHost {
  /** The element that scrolls with the pages */
  page: HTMLElement;
  canvas: CanvasView;
  wasm: WasmBridge;
  eventBus: EventBus;
  /** Null without a caret in the text */
  caret(): DocumentPosition | null;
  update(): void;
}

export function initContentsButton({ page, canvas, wasm, eventBus, caret, update }: ContentsButtonHost): void {
  const button = make('button', 'tb-btn contents-button');
  button.type = 'button';
  button.hidden = true;
  button.title = t('command.insert.contentsUpdate.label');
  button.setAttribute('aria-label', button.title);
  const icon = make('span', 'icon icon-refresh');
  icon.setAttribute('aria-hidden', 'true');
  button.append(icon);
  // The text keeps its focus and its caret.
  button.addEventListener('mousedown', (event) => { event.preventDefault(); event.stopPropagation(); });
  button.addEventListener('click', update);

  let all: TableOfContentsInfo[] | null = null;
  let line: Point | null = null;
  let frame = 0;
  let changed: ReturnType<typeof setTimeout> | undefined;
  const show = (): void => {
    frame = 0;
    const pos = wasm.pageCount > 0 ? caret() : null;
    all ??= wasm.pageCount > 0 ? wasm.getTablesOfContents() : [];
    const here = pos && all.length ? contentsAt(all, pos) : undefined;
    button.hidden = !here?.canUpdate || !line;
    if (button.hidden || !here || !line) return;
    const top = placeOf(here, line);
    const virtual = canvas.getVirtualScroll();
    const zoom = canvas.getViewportManager().getZoom();
    if (button.parentElement !== page) page.append(button);
    const left = virtual.getPageLeftResolved(top.pageIndex, page.clientWidth) + top.x * zoom;
    button.style.left = `${Math.max(SPACE, left - button.offsetWidth - SPACE)}px`;
    button.style.top = `${virtual.getPageOffset(top.pageIndex) + top.y * zoom}px`;
  };
  /** The first line, or the line of the caret if the first one is on another page */
  const placeOf = ({ place: { section, para, cellPath } }: TableOfContentsInfo, now: Point): Point => {
    try {
      const first = cellPath.length
        ? wasm.getCursorRectByPath(section, para, JSON.stringify(cellPath.map(([controlIndex, cellIndex, cellParaIndex]) => ({ controlIndex, cellIndex, cellParaIndex }))), 0)
        : wasm.getCursorRect(section, para, 0);
      return first.pageIndex === now.pageIndex ? first : now;
    } catch { return now; }
  };
  const later = (): void => { frame ||= requestAnimationFrame(show); };
  for (const name of ['document-changed', 'document-mutated', 'history-jumped', 'document-swapped', 'document-layout-refreshed', 'document-view-changed']) {
    eventBus.on(name, (_reason, change) => {
      clearTimeout(changed);
      // The engine looks in the full document for these fields. A letter adds none and moves none.
      if (!all || !changedOnlyLetters(change)) all = null;
      else if (all.length) changed = setTimeout(() => { all = null; later(); }, AFTER_TYPING_MS);
      later();
    });
  }
  eventBus.on('cursor-rect-updated', (point) => { line = point as Point; later(); });
  eventBus.on('zoom-changed', later);
}
