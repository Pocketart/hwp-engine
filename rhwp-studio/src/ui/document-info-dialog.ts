import { openFormDialog } from './form-dialog';
import { make, textField } from './panel-controls';
import { tabRow } from './tabs';
import type { DocumentSummary } from '@/core/types';
import type { DocumentCounts } from '@/core/document-counts';
import { getLocale, t } from '../i18n/index.ts';

const WRITTEN = ['title', 'subject', 'author', 'date', 'keywords', 'comments'] as const;

/** 파일 > 문서 정보: what the document says about itself, and what it contains. */
export function openDocumentInfoDialog(options: {
  first: 'summary' | 'counts';
  summary: DocumentSummary;
  counts: DocumentCounts;
  apply: (changes: Partial<DocumentSummary>) => void;
}): void {
  const { summary, counts } = options;
  const now = { ...summary };
  const fields = WRITTEN.map((key) => {
    const field = textField({ label: t(key === 'title' ? 'dialog.documentInfo.title.field' : `dialog.documentInfo.${key}`), lines: key === 'comments' ? 4 : 1, onChange: (text) => { now[key] = text; } });
    field.set(summary[key]);
    return field.element;
  });
  const written = make('div', 'form-dialog-part');
  written.append(...fields);

  const list = make('dl', 'info-list');
  const row = (label: string, value: string): void => { list.append(make('dt', '', label), make('dd', '', value)); };
  const number = new Intl.NumberFormat(getLocale());
  for (const key of ['characters', 'charactersWithoutSpaces', 'words', 'pages', 'tables', 'pictures', 'textBoxes'] as const) {
    row(t(`dialog.documentInfo.${key}`), number.format(counts[key]));
  }
  const day = new Intl.DateTimeFormat(getLocale(), { dateStyle: 'long', timeStyle: 'short' });
  const date = (text: string): string => (text && !Number.isNaN(Date.parse(text)) ? day.format(new Date(text)) : '');
  for (const [key, value] of [['createdAt', date(summary.createdAt)], ['lastSavedAt', date(summary.lastSavedAt)], ['lastSavedBy', summary.lastSavedBy]]) {
    if (value) row(t(`dialog.documentInfo.${key}`), value);
  }
  const counted = make('div', 'form-dialog-part');
  counted.append(list);

  const tabs = tabRow([
    { id: 'summary', title: t('dialog.documentInfo.tab.summary'), panel: written },
    { id: 'counts', title: t('dialog.documentInfo.tab.counts'), panel: counted },
  ], options.first);
  openFormDialog({
    title: t('dialog.documentInfo.title'),
    width: 460,
    parts: [tabs, written, counted],
    confirm: () => {
      const changes = Object.fromEntries(WRITTEN.filter((key) => now[key] !== summary[key]).map((key) => [key, now[key]]));
      if (Object.keys(changes).length) options.apply(changes);
    },
  });
}
