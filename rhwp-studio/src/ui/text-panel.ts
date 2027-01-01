/**
 * The letters, the paragraph and the styles in the panel at the right, for the selected text or the place of the caret.
 *
 * It has what a person changes often. The dialogs of the menu Format have the rest, and a button opens them.
 */
import type { CommandServices } from '@/command/types';
import type { CharProperties, ParaProperties } from '@/core/types';
import type { PluginSidePanelSpec } from '@/plugin/types';
import { getLocalFonts } from '@/core/local-fonts';
import { styleKey } from '../command/hancom-keys.ts';
import { formatShortcutLabel } from '../engine/navigation-keymap.ts';
import { compareFontNames } from '../core/font-name-order.ts';
import { paragraphLengthFromPt } from '../core/paragraph-spacing.ts';
import { livePanel } from './live-panel.ts';
import { checkField, choiceField, colorField, commandButtons, grid, make, numberField, section, selectField, switchRow, tabbed } from './panel-controls.ts';
import { addStyle, deleteStyle, editStyle, type StyleEntry } from './style-actions.ts';
import { BASE_FONTS } from './toolbar.ts';
import { t } from '../i18n/index.ts';

export const TEXT_PANEL_ID = 'text';

/** The seven scripts of a document, in the order of its lists. */
const SCRIPTS = ['all', '0', '1', '2', '3', '4', '5', '6'] as const;
const SCRIPT_NAMES = ['label', 'label.x885288', 'label.x8a6f8c', 'label.xd19d19', 'label.xfeeb82', 'label.x6a36a4', 'label.x35b98e', 'label.x2f0255'];
/** Each one has a value for each script: width of letters, space between them, size and height. */
const BY_SCRIPT = [['ratios', 50, 200, 'ratio'], ['spacings', -50, 50, 'spacing'], ['relativeSizes', 10, 250, 'relativeSize'], ['charOffsets', -100, 100, 'offset']] as const;
const LETTERS = ['bold', 'italic', 'underline', 'strikethrough', 'superscript', 'subscript', 'outline', 'emboss', 'engrave'] as const;
const ALIGNMENTS = [['justify', ''], ['left', '.x76c4c8'], ['center', '.xd11292'], ['right', '.x90ce12'], ['distribute', '.x3ea503'], ['split', '.x0ef550']] as const;
const LINE_KINDS = [['Percent', '.x48248d'], ['Fixed', '.xa82cae'], ['SpaceOnly', '.x84b71a'], ['Minimum', '.x153b4a']] as const;
const KEEP = ['widowOrphan', 'keepWithNext', 'keepLines', 'pageBreakBefore'] as const;

const toPt = (px: number | undefined): number => (px ?? 0) * 0.75;
const same = (values: readonly number[] | undefined, slot: number | null): number | null => {
  if (!values?.length) return null;
  if (slot !== null) return values[slot] ?? null;
  return values.every((value) => value === values[0]) ? values[0] : null;
};

export function textPanel(services: CommandServices, dispatch: (command: string) => void): PluginSidePanelSpec {
  const { wasm, eventBus } = services;
  let letters: CharProperties = {};
  let paragraph: ParaProperties = {};
  const setLetters = (props: CharProperties): void => { eventBus.emit('format-char', props); };
  const setParagraph = (props: Partial<ParaProperties>): void => services.getInputHandler()?.applyParaPropsAtCursor(props);

  const lettersTab = () => {
    const slot = (): number | null => (script.select.value === 'all' ? null : Number(script.select.value));
    const script = selectField({
      label: t('ui.textPanel.script'),
      choices: SCRIPTS.map((value, index) => [value, t(index === 0 ? 'ui.fontLang.option.all' : `dialog.charShape.${SCRIPT_NAMES[index]}`)] as const),
      onChange: () => show(),
    });
    const font = selectField<string>({
      label: t('ui.textPanel.font'),
      choices: [],
      onChange: (name) => {
        const only = slot();
        const fontSlotIds = wasm.resolveFontSlotIds(Array.from({ length: 7 }, (_, index) => (only === null || index === only ? name : null)));
        if (fontSlotIds) setLetters({ fontSlotIds });
      },
    });
    const fillFonts = (): void => {
      const names = new Set([...(wasm.getDocumentInfo().fontsUsed ?? []), ...BASE_FONTS, ...getLocalFonts()].map((name) => name.trim()).filter(Boolean));
      font.select.replaceChildren(...[...names].sort(compareFontNames).map((name) => new Option(name)));
    };
    // The list can have hundreds of names, so it gets them when a person goes to it.
    for (const name of ['focus', 'pointerdown']) font.select.addEventListener(name, () => {
      if (font.select.options.length > 1) return;
      const now = font.select.value;
      fillFonts();
      showFont(now);
    });
    const showFont = (name: string): void => {
      if (![...font.select.options].some((option) => option.value === name)) font.select.add(new Option(name));
      font.set(name);
    };
    const size = numberField({ label: t('ui.textPanel.size'), unit: 'pt', min: 1, max: 4096, onChange: (pt) => setLetters({ fontSize: Math.round(pt * 100) }) });
    const switches = switchRow(t('ui.textPanel.attributes'), LETTERS.map((name) => {
      const icon = name === 'strikethrough' ? 'strike' : name;
      return { name, text: t(`ui.textPanel.${name}`), ...(['outline', 'emboss', 'engrave'].includes(name) ? { letter: `sb-${name}` } : { icon }) };
    }), (name) => dispatch(`format:${name}`));
    const color = colorField({ label: t('ui.textPanel.color'), onChange: (value) => setLetters({ textColor: value ?? '#000000' }) });
    const shade = colorField({ label: t('ui.textPanel.shade'), none: t('ui.pagePanel.fill.none'), onChange: (value) => setLetters({ shadeColor: value ?? '#ffffff' }) });
    const byScript = BY_SCRIPT.map(([key, min, max, name]) => ({ key, field: numberField({
      label: t(`ui.textPanel.${name}`), unit: '%', min, max, step: 1, digits: 0,
      onChange: (value) => {
        const only = slot();
        setLetters({ [key]: Array.from({ length: 7 }, (_, index) => (only === null || index === only ? value : letters[key]?.[index] ?? value)) });
      },
    }) }));
    const show = (): void => {
      const only = slot();
      showFont((only === null ? letters.fontFamily : letters.fontFamilies?.[only]) ?? '');
      size.set((letters.fontSize ?? 1000) / 100);
      switches.set(new Set(LETTERS.filter((name) => (name === 'outline' ? letters.outlineType : letters[name]))));
      color.set(letters.textColor ?? '#000000');
      shade.set(letters.shadeColor && letters.shadeColor.toLowerCase() !== '#ffffff' ? letters.shadeColor : null);
      for (const { key, field } of byScript) field.set(same(letters[key], only));
    };
    const more = commandButtons([{ id: 'format:char-shape', text: t('command.format.charShape.label') }, { id: 'format:clear', text: t('command.format.clear.label') }], dispatch);
    return {
      parts: [
        section(t('ui.textPanel.font'), grid(script.element, size.element), font.element),
        section(t('ui.textPanel.attributes'), switches.element, grid(color.element, shade.element)),
        section(t('ui.textPanel.width'), grid(...byScript.map(({ field }) => field.element))),
        section(t('ui.panels.more'), more),
      ],
      show,
      flush: () => { for (const field of [size, ...byScript.map((one) => one.field)]) field.flush(); },
      forget: () => font.select.replaceChildren(),
    };
  };

  const paragraphTab = () => {
    const align = switchRow(t('ui.textPanel.align'), ALIGNMENTS.map(([name, key]) => ({ name, text: t(`dialog.paraShape.label${key}`), icon: `align-${name}` })),
      (name) => dispatch(`format:align-${name}`));
    align.element.classList.add('sp-align');
    const length = (key: 'marginLeft' | 'marginRight' | 'spacingBefore' | 'spacingAfter') => numberField({
      label: t(`ui.textPanel.${key}`), unit: 'pt', max: 999, step: 1, onChange: (pt) => setParagraph({ [key]: paragraphLengthFromPt(pt) }),
    });
    const [left, right, before, after] = [length('marginLeft'), length('marginRight'), length('spacingBefore'), length('spacingAfter')];
    let first: 'normal' | 'indent' | 'hanging' = 'normal';
    const setFirst = (pt: number): void => setParagraph({ indent: paragraphLengthFromPt(first === 'hanging' ? -pt : first === 'indent' ? pt : 0) });
    const firstLine = choiceField({
      label: t('ui.textPanel.firstLine'),
      choices: (['normal', 'indent', 'hanging'] as const).map((value) => ({ value, text: t(`ui.textPanel.firstLine.${value}`) })),
      // The width of one letter is the usual start.
      onChange: (value) => { first = value; setFirst(Math.abs(toPt(paragraph.indentPx)) || (letters.fontSize ?? 1000) / 100); },
    });
    const firstWidth = numberField({ label: t('ui.textPanel.firstLine.width'), unit: 'pt', max: 999, step: 1, onChange: (pt) => { if (first === 'normal') first = 'indent'; setFirst(pt); } });
    const lineHeight = (): number => (letters.fontSize ?? 1000) / 100;
    const kind = selectField({
      label: t('ui.textPanel.lineKind'),
      choices: LINE_KINDS.map(([value, key]) => [value, t(`dialog.paraShape.label${key}`)] as const),
      // The new kind starts with about the same distance.
      onChange: (value) => setParagraph(value === 'Percent' ? { lineSpacingType: value, lineSpacing: 160 }
        : { lineSpacingType: value, lineSpacing: Math.round(lineHeight() * (value === 'SpaceOnly' ? 0.6 : 1.6) * 100) }),
    });
    const percent = numberField({ label: t('ui.textPanel.lineSpacing'), unit: '%', max: 500, step: 10, digits: 0, onChange: (value) => setParagraph({ lineSpacingType: 'Percent', lineSpacing: value }) });
    const points = numberField({ label: t('ui.textPanel.lineSpacing'), unit: 'pt', max: 999, step: 1, onChange: (pt) => setParagraph({ lineSpacing: Math.round(pt * 100) }) });
    const keep = KEEP.map((key) => ({ key, field: checkField({ label: t(`ui.textPanel.${key}`), onChange: (on) => setParagraph({ [key]: on }) }) }));
    const more = commandButtons([{ id: 'format:para-shape', text: t('command.format.paraShape.label') }, { id: 'format:para-num-shape', text: t('command.format.paraNumShape.label') }], dispatch);
    return {
      parts: [
        section(t('ui.textPanel.align'), align.element),
        section(t('ui.textPanel.margin'), grid(left.element, right.element), firstLine.element, firstWidth.element),
        section(t('ui.textPanel.space'), grid(kind.element, percent.element, points.element), grid(before.element, after.element)),
        section(t('ui.textPanel.keep'), ...keep.map(({ field }) => field.element)),
        section(t('ui.panels.more'), more),
      ],
      show: () => {
        align.set(new Set([paragraph.alignment ?? 'justify']));
        left.set(toPt(paragraph.marginLeftPx ?? paragraph.marginLeft));
        right.set(toPt(paragraph.marginRightPx ?? paragraph.marginRight));
        before.set(toPt(paragraph.spacingBeforePx ?? paragraph.spacingBefore));
        after.set(toPt(paragraph.spacingAfterPx ?? paragraph.spacingAfter));
        const indent = toPt(paragraph.indentPx ?? paragraph.indent);
        first = indent > 0 ? 'indent' : indent < 0 ? 'hanging' : 'normal';
        firstLine.set(first);
        firstWidth.set(Math.abs(indent));
        const now = paragraph.lineSpacingType ?? 'Percent';
        kind.set(now as (typeof LINE_KINDS)[number][0]);
        percent.element.hidden = now !== 'Percent';
        points.element.hidden = now === 'Percent';
        if (now === 'Percent') percent.set(paragraph.lineSpacing ?? 160);
        else points.set(toPt(paragraph.lineSpacing));
        for (const { key, field } of keep) field.set(!!paragraph[key]);
      },
      flush: () => { for (const field of [left, right, firstWidth, paragraph.lineSpacingType === 'Percent' ? percent : points, before, after]) field.flush(); },
    };
  };

  const stylesTab = (update: () => void) => {
    const list = make('ul', 'sp-list');
    list.setAttribute('aria-label', t('ui.textPanel.tab.styles'));
    let styles: StyleEntry[] = [];
    let shown = '';
    const current = (): StyleEntry | undefined => styles.find((style) => style.id === services.getInputHandler()?.getCurrentStyleId());
    const action = (text: string, run: () => void): HTMLButtonElement => {
      const button = make('button', 'sp-button', text);
      button.type = 'button';
      button.addEventListener('click', run);
      return button;
    };
    const change = action(t('ui.textPanel.style.change'), () => { const style = current(); if (style) editStyle(services, style.id, update); });
    const remove = action(t('ui.textPanel.style.delete'), () => { const style = current(); if (style) deleteStyle(services, style); });
    const buttons = make('div', 'sp-buttons');
    buttons.append(action(t('ui.textPanel.style.add'), () => addStyle(services, update)), change, remove);
    return {
      parts: [section(t('ui.textPanel.tab.styles'), list, buttons)],
      show: () => {
        styles = wasm.getStyleList();
        const text = JSON.stringify(styles);
        if (text !== shown) {
          shown = text;
          list.replaceChildren(...styles.map((style, index) => {
            const row = make('li');
            const button = make('button', 'sp-row');
            button.type = 'button';
            button.dataset.style = String(style.id);
            button.append(make('span', 'sp-row-name', style.name), make('kbd', 'sp-row-key', formatShortcutLabel(styleKey(index + 1))));
            button.addEventListener('click', () => services.getInputHandler()?.applyStyle(style.id));
            row.append(button);
            return row;
          }));
        }
        const now = current();
        for (const button of list.querySelectorAll<HTMLElement>('.sp-row')) {
          if (button.dataset.style === String(now?.id)) button.setAttribute('aria-current', 'true');
          else button.removeAttribute('aria-current');
        }
        remove.disabled = !now || now.id === 0;
      },
      flush: () => {},
    };
  };

  return livePanel(services, dispatch, {
    id: TEXT_PANEL_ID,
    title: t('ui.panels.text'),
    events: ['cursor-format-changed', 'cursor-para-changed', 'cursor-style-changed', 'local-fonts-changed'],
    build: (update) => {
      const letterPage = lettersTab();
      const contents = { letters: letterPage, paragraph: paragraphTab(), styles: stylesTab(update) };
      let chosen: keyof typeof contents = 'letters';
      const tabs = tabbed('text', Object.entries(contents).map(([name, { parts }]) => ({ name, title: t(`ui.textPanel.tab.${name}`), parts })),
        (name) => { chosen = name as keyof typeof contents; update(); });
      for (const name of ['document-swapped', 'local-fonts-changed']) eventBus.on(name, letterPage.forget);
      return {
        parts: tabs.parts,
        flush: () => contents[chosen].flush(),
        refresh: () => {
          const input = services.getInputHandler();
          if (!input) return;
          try {
            letters = input.getCharProperties();
            paragraph = input.getParaProperties('spacing');
          } catch { return; /* The caret is at a place without letters, for example at an object. */ }
          contents[chosen].show();
        },
      };
    },
  });
}
