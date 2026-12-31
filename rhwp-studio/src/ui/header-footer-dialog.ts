import { openFormDialog } from './form-dialog';
import { checkField, choiceField, selectField } from './panel-controls';
import { t } from '../i18n/index.ts';

export interface HeaderFooterChoice {
  isHeader: boolean;
  /** 0 is each page, 1 the even pages, 2 the odd pages. */
  applyTo: 0 | 1 | 2;
  /** 0 is empty. 1 to 5 are the ready contents, 6 to 10 the same ones in bold with a line below. */
  templateId: number;
}

/** 쪽 > 머리말/꼬리말: the kind, the pages and the first content. The caret then stands in the header or the footer. */
export function openHeaderFooterDialog(apply: (choice: HeaderFooterChoice) => void): void {
  const choice = { kind: 'header', pages: '0', content: '0', strong: false };
  const kind = choiceField({
    label: t('dialog.headerFooter.kind'),
    choices: [
      { value: 'header', text: t('menu.page.label.xa76ec3'), icon: 'header' },
      { value: 'footer', text: t('menu.page.label.xb0333e'), icon: 'footer' },
    ],
    onChange: (value) => { choice.kind = value; },
  });
  const pages = selectField({
    label: t('dialog.headerFooter.pages'),
    choices: [
      ['0', t('menu.page.label.xac51a1')], ['2', t('menu.page.label.xf8c0bd')], ['1', t('menu.page.label.xcf8117')],
    ],
    onChange: (value) => { choice.pages = value; },
  });
  const content = selectField({
    label: t('dialog.headerFooter.content'),
    choices: ['empty', 'left', 'center', 'right', 'numberFile', 'fileNumber']
      .map((name, index) => [String(index), t(`dialog.headerFooter.content.${name}`)] as const),
    onChange: (value) => { choice.content = value; strong.element.inert = value === '0'; },
  });
  const strong = checkField({ label: t('dialog.headerFooter.strong'), onChange: (on) => { choice.strong = on; } });
  kind.set('header');
  strong.element.inert = true;
  openFormDialog({
    title: t('command.page.headerFooter.registryLabel'),
    parts: [kind.element, pages.element, content.element, strong.element],
    confirm: () => {
      const content = Number(choice.content);
      apply({
        isHeader: choice.kind === 'header',
        applyTo: Number(choice.pages) as 0 | 1 | 2,
        templateId: content && choice.strong ? content + 5 : content,
      });
    },
  });
}
