import { openFormDialog } from './form-dialog';
import { checkField, choiceField, make, selectField, textField } from './panel-controls';
import { t } from '../i18n/index.ts';

export interface OverlapChoice {
  text: string;
  shape: number;
  innerSize: number;
  overlap: boolean;
}

/** The shapes of the file, in the order of its numbers. The first one has no shape. */
const SHAPES = ['', '◯', '●', '□', '■', '△', '▲', '☼', '◇', '◆', '▢', '♲', '♺', '♻'];
/** In the file, 100 % is -3 and each step is 10 %. */
const SIZES = Array.from({ length: 11 }, (_, step) => [String(step - 8), `${50 + step * 10}%`] as const);

/** 입력 > 글자 겹치기: one to nine characters in a circle, a box or another shape. */
export function openOverlapDialog(first: string, apply: (choice: OverlapChoice) => void): void {
  const choice: OverlapChoice = { text: first, shape: 1, innerSize: -3, overlap: true };
  const error = make('p', 'form-dialog-error');
  error.setAttribute('role', 'alert');
  const text = textField({ label: t('dialog.overlap.text'), max: 9, onChange: (value) => { choice.text = value.replace(/\s/g, ''); error.textContent = ''; } });
  const shape = choiceField({
    label: t('dialog.overlap.shape'),
    choices: SHAPES.map((glyph, index) => ({ value: String(index), text: glyph || t('dialog.overlap.noShape') })),
    onChange: (value) => { choice.shape = Number(value); },
  });
  shape.element.classList.add('glyph-choice');
  const size = selectField({ label: t('dialog.overlap.size'), choices: SIZES, onChange: (value) => { choice.innerSize = Number(value); } });
  const together = checkField({ label: t('dialog.overlap.together'), onChange: (on) => { choice.overlap = on; } });
  text.set(first);
  shape.set('1');
  size.set('-3');
  together.set(true);
  openFormDialog({
    title: t('dialog.overlap.title'),
    width: 400,
    confirmText: t('dialog.compose.insert'),
    parts: [text.element, make('h3', 'sp-heading', t('dialog.overlap.shape')), shape.element, size.element, together.element, error],
    confirm: () => {
      if (!choice.text) { error.textContent = t('dialog.overlap.needText'); return false; }
      apply(choice);
    },
  });
}

export interface RubyChoice {
  mainText: string;
  rubyText: string;
  below: boolean;
}

/** 입력 > 덧말 넣기: small text above or below a word. */
export function openRubyDialog(mainText: string, apply: (choice: RubyChoice) => void): void {
  const choice: RubyChoice = { mainText, rubyText: '', below: false };
  const error = make('p', 'form-dialog-error');
  error.setAttribute('role', 'alert');
  const main = textField({ label: t('dialog.ruby.main'), onChange: (value) => { choice.mainText = value; error.textContent = ''; } });
  const ruby = textField({ label: t('dialog.ruby.ruby'), onChange: (value) => { choice.rubyText = value; error.textContent = ''; } });
  const place = choiceField({
    label: t('dialog.ruby.place'),
    choices: [{ value: 'above', text: t('dialog.ruby.above') }, { value: 'below', text: t('dialog.ruby.below') }],
    onChange: (value) => { choice.below = value === 'below'; },
  });
  main.set(mainText);
  place.set('above');
  openFormDialog({
    title: t('dialog.ruby.title'),
    confirmText: t('dialog.compose.insert'),
    parts: [main.element, ruby.element, make('h3', 'sp-heading', t('dialog.ruby.place')), place.element, error],
    confirm: () => {
      if (!choice.mainText.trim() || !choice.rubyText.trim()) { error.textContent = t('dialog.ruby.needText'); return false; }
      apply(choice);
    },
  });
}
