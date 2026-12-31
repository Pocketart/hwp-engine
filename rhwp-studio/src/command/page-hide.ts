/** What does not show on one page: Hancom's 감추기. The document keeps it as a control on that page. */
import type { CommandServices } from './types';
import type { CursorRect } from '@/core/types';
import { PAGE_HIDE_KEYS, type PageHide } from '@/core/page-hide';
import { cellPathForEdit } from '@/engine/command';

/** The place of the caret on its page in pixels, also while the caret is in a header, a footer or a note. */
export function caretRect(services: CommandServices): CursorRect | null {
  return (services.getInputHandler() as unknown as { cursor?: { rect?: CursorRect | null } } | null)?.cursor?.rect ?? null;
}

/** Changes what the page of the caret hides, as one step of undo. */
export function changePageHide(services: CommandServices, change: (now: PageHide) => PageHide): void {
  const ih = services.getInputHandler();
  if (!ih) return;
  const page = caretRect(services)?.pageIndex ?? 0;
  const now = services.wasm.getPageHide(page);
  const next = change(now);
  if (PAGE_HIDE_KEYS.every((key) => now[key] === next[key])) return;
  const pos = ih.getCursorPosition();
  // A header, a footer and a note have their own places. The control then goes to the first text of the page.
  const start = ih.isInSeparateCaretSpace() ? services.wasm.getPositionOfPage(page) : null;
  const inCell = !start && pos.parentParaIndex !== undefined;
  const para = start ? start.para ?? 0 : pos.parentParaIndex ?? pos.paragraphIndex;
  const path = inCell ? JSON.stringify(cellPathForEdit(pos)) : '[]';
  const offset = start ? start.charOffset ?? 0 : pos.charOffset;
  ih.executeOperation({
    kind: 'snapshot',
    operationType: 'pageHide',
    operation: (wasm) => {
      wasm.setPageHideOnPage(page, para, path, offset, next);
      return pos;
    },
    meta: { actionId: 'page:hide', domain: 'page', refresh: 'full', dirtyScope: 'document' },
  });
}
