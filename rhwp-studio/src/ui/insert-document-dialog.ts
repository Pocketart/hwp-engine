/** 입력 > 문서 끼워 넣기: which part of its format the content of a file keeps. */
import { KEPT_FORMATS, type KeptFormat } from '@/core/inserted-document';
import { openFormDialog } from './form-dialog';
import { checkField, make } from './panel-controls';
import { t } from '../i18n/index.ts';

interface InsertDocumentDialog {
  /** The name of the file. */
  name: string;
  /** A cell has no pages of its own. */
  inCell: boolean;
  apply(keep: KeptFormat): void;
}

export function openInsertDocumentDialog({ name, inCell, apply }: InsertDocumentDialog): void {
  // The number of check boxes that are on. A style contains the format of its text, so each box needs those before it.
  let kept = 0;
  const choices = inCell ? KEPT_FORMATS.filter((format) => format !== 'pages') : KEPT_FORMATS;
  const boxes = choices.map((format, index) => checkField({
    label: t(`dialog.insertDocument.${format}`),
    onChange: (on) => { kept = on ? index + 1 : index; show(); },
  }));
  const show = (): void => boxes.forEach((box, index) => box.set(index < kept));
  show();
  const file = make('p', 'sp-note', name);
  file.dir = 'auto';
  openFormDialog({
    title: t('dialog.insertDocument.title'),
    confirmText: t('dialog.insertDocument.run'),
    parts: [file, ...boxes.map(({ element }) => element)],
    confirm: () => apply(kept === 0 ? 'nothing' : choices[kept - 1]),
  });
}
