import { openFormDialog } from './form-dialog';
import { checkField, make } from './panel-controls';
import { PAGE_HIDE_KEYS, type PageHide } from '@/core/page-hide';
import { t } from '../i18n/index.ts';

/** 쪽 > 감추기: the six things that the page of the caret can hide, for example the number on a cover. */
export function openPageHideDialog(now: PageHide, apply: (next: PageHide) => void): void {
  const next = { ...now };
  const fields = PAGE_HIDE_KEYS.map((key) => {
    const field = checkField({ label: t(`dialog.pageHide.${key}`), onChange: (on) => { next[key] = on; } });
    field.set(now[key]);
    return field.element;
  });
  openFormDialog({
    title: t('dialog.pageHide.title'),
    parts: [make('h3', 'sp-heading', t('dialog.pageHide.what')), ...fields],
    confirm: () => apply(next),
  });
}
