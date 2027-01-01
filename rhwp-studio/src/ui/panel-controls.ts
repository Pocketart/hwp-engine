/** The fields of the panels at the right. A field gives a new value at once, and `set` shows the value of the document. */
import { readingKey } from './direction.ts';
import { DropDown } from './drop-down.ts';
import { fillPalette, TEXT_COLORS } from './color-palette.ts';
import { t } from '../i18n/index.ts';

export interface Field<T> {
  element: HTMLElement;
  set(value: T): void;
}

let count = 0;
const nextId = (): string => `panel-field-${++count}`;

export function make<K extends keyof HTMLElementTagNameMap>(tag: K, className = '', text = ''): HTMLElementTagNameMap[K] {
  const element = document.createElement(tag);
  if (className) element.className = className;
  if (text) element.textContent = text;
  return element;
}

export function section(title: string, ...parts: HTMLElement[]): HTMLElement {
  const element = make('section', 'sp-section');
  const heading = make('h3', 'sp-heading', title);
  heading.id = nextId();
  element.setAttribute('aria-labelledby', heading.id);
  element.append(heading, ...parts);
  return element;
}

export function grid(...parts: HTMLElement[]): HTMLElement {
  const element = make('div', 'sp-grid');
  element.append(...parts);
  return element;
}

/** `box` has the control and what is beside it. */
function labelled(label: string, control: HTMLElement, box = control): HTMLElement {
  const element = make('div', 'sp-field');
  const name = make('label', 'sp-label', label);
  control.id ||= nextId();
  name.htmlFor = control.id;
  element.append(name, box);
  return element;
}

const STEP_PAUSE_MS = 250;

/**
 * A number with its unit. Typed text counts after Enter or when the field loses the focus. The arrows of the field make
 * many steps, so the document changes after a short pause. `null` shows an empty field, for values that differ.
 */
export interface NumberField extends Field<number | null> { flush(): void; disable(off: boolean): void }

export function numberField(options: { label: string; unit?: string; min?: number; max?: number; step?: number; digits?: number; onChange(value: number): void }): NumberField {
  const { min = 0, max = Infinity, digits = 1 } = options;
  const input = make('input', 'sp-input');
  input.type = 'number';
  input.min = String(min);
  input.step = String(options.step ?? 0.5);
  if (options.max !== undefined) input.max = String(options.max);
  const box = make('div', 'sp-length');
  box.append(input, make('span', 'sp-unit', options.unit));
  const element = labelled(options.label, input, box);

  let shown = '';
  let timer: number | undefined;
  const commit = (): void => {
    window.clearTimeout(timer);
    timer = undefined;
    const value = Number(input.value);
    if (input.value === shown) return;
    if (input.value === '' || !Number.isFinite(value)) {
      input.value = shown;
      return;
    }
    const allowed = Math.min(max, Math.max(min, value));
    shown = input.value = allowed.toFixed(digits);
    options.onChange(allowed);
  };
  input.addEventListener('input', (event) => {
    window.clearTimeout(timer);
    // An arrow has no kind of input. Typed text has one.
    timer = (event as InputEvent).inputType ? undefined : window.setTimeout(commit, STEP_PAUSE_MS);
  });
  input.addEventListener('change', () => { if (timer === undefined) commit(); });
  input.addEventListener('blur', commit);
  // A click selects the old value, so that the new one replaces it. The second click puts the caret into the text.
  let entered = false;
  input.addEventListener('focus', () => { entered = true; input.select(); });
  input.addEventListener('mouseup', () => { if (entered) input.select(); entered = false; });
  // After a click on a selection, the browser takes the selection away. A dialog can give the field the focus before the click.
  input.addEventListener('mousedown', () => { if (entered) window.getSelection()?.removeAllRanges(); });
  input.addEventListener('keydown', () => { entered = false; });
  input.addEventListener('keydown', (event) => { if (event.key === 'Enter') { commit(); input.select(); } });
  return {
    element,
    set: (value) => {
      window.clearTimeout(timer);
      timer = undefined;
      shown = input.value = value === null ? '' : value.toFixed(digits);
    },
    flush: commit,
    disable: (off) => { input.disabled = off; },
  };
}

/** A length in mm */
export function lengthField(options: { label: string; max?: number; onChange(mm: number): void }): NumberField {
  return numberField({ ...options, unit: 'mm' });
}

/** A line of text, or some lines. `onChange` runs at each letter, and `onCommit` when the field loses the focus. */
export function textField(options: { label: string; max?: number; lines?: number; onChange?(text: string): void; onCommit?(text: string): void }): Field<string> {
  const input = make(options.lines && options.lines > 1 ? 'textarea' : 'input', 'sp-input');
  if (options.max) input.maxLength = options.max;
  if (input instanceof HTMLTextAreaElement) input.rows = options.lines!;
  input.addEventListener('input', () => options.onChange?.(input.value));
  input.addEventListener('change', () => options.onCommit?.(input.value));
  // A refresh must not take away the text that a person writes at the moment.
  return { element: labelled(options.label, input), set: (text) => { if (document.activeElement !== input || options.onChange) input.value = text; } };
}

export function selectField<T extends string>(options: { label: string; choices: readonly (readonly [T, string])[]; onChange(value: T): void }): Field<T> & { select: HTMLSelectElement } {
  const select = make('select', 'sp-input');
  for (const [value, text] of options.choices) select.append(new Option(text, value));
  select.addEventListener('change', () => options.onChange(select.value as T));
  const box = make('span', 'sp-select');
  box.append(select, make('span', 'tb-arrow'));
  return { element: labelled(options.label, select, box), select, set: (value) => { select.value = value; } };
}

/** One choice of a few, as buttons in a row. */
export function choiceField<T extends string>(options: { label: string; choices: readonly { value: T; text: string; icon?: string }[]; onChange(value: T): void }): Field<T> {
  const element = make('div', options.choices.some((choice) => choice.icon) ? 'sp-choice sp-with-icons' : 'sp-choice');
  element.setAttribute('role', 'radiogroup');
  element.setAttribute('aria-label', options.label);
  const name = nextId();
  const inputs = options.choices.map(({ value, text, icon }) => {
    const label = make('label', 'sp-option');
    const input = make('input');
    input.type = 'radio';
    input.name = name;
    input.value = value;
    input.addEventListener('change', () => options.onChange(value));
    label.append(input);
    if (icon) {
      const picture = make('span', `icon icon-${icon}`);
      picture.setAttribute('aria-hidden', 'true');
      label.append(picture);
    }
    label.append(make('span', '', text));
    element.append(label);
    return input;
  });
  return { element, set: (value) => { for (const input of inputs) input.checked = input.value === value; } };
}

/**
 * Buttons in a row that are on or off, for example bold and italic. `set` gets the names of those that are on. A button
 * without an icon shows a letter with the class `letter`.
 */
export function switchRow(label: string, switches: readonly { name: string; text: string; icon?: string; letter?: string }[], onClick: (name: string) => void): Field<ReadonlySet<string>> {
  const element = make('div', 'sp-sides');
  element.setAttribute('role', 'group');
  element.setAttribute('aria-label', label);
  const buttons = switches.map(({ name, text, icon, letter }) => {
    const button = make('button', 'tb-btn');
    button.type = 'button';
    button.title = text;
    button.setAttribute('aria-label', text);
    const picture = icon ? make('span', `icon icon-${icon}`) : make('span', `sb-ga ${letter}`, t('ui.letterSample'));
    picture.setAttribute('aria-hidden', 'true');
    button.append(picture);
    button.addEventListener('click', () => onClick(name));
    element.append(button);
    return { name, button };
  });
  return {
    element,
    set: (on) => { for (const { name, button } of buttons) button.setAttribute('aria-pressed', String(on.has(name))); },
  };
}

/** Commands of the menus as buttons with text. A command that cannot run is gray. */
export function commandButtons(commands: readonly { id: string; text: string }[], dispatch: (id: string) => void): HTMLElement & { refresh(enabled: (id: string) => boolean): void } {
  const element = Object.assign(make('div', 'sp-buttons'), {
    refresh: (enabled: (id: string) => boolean): void => {
      for (const button of element.querySelectorAll<HTMLButtonElement>('button')) button.disabled = !enabled(button.dataset.cmd!);
    },
  });
  for (const { id, text } of commands) {
    const button = make('button', 'sp-button', text);
    button.type = 'button';
    button.dataset.cmd = id;
    button.addEventListener('click', () => dispatch(id));
    element.append(button);
  }
  return element;
}

/** Pages with tabs above them. `parts` go into the panel in this order. */
export function tabbed(id: string, pages: readonly { name: string; title: string; parts: readonly HTMLElement[] }[], onSelect: (name: string) => void = () => {}): { parts: [HTMLElement, HTMLElement]; select(name: string): void } {
  const tabs = make('div', 'sp-tabs');
  tabs.setAttribute('role', 'tablist');
  const body = make('div', 'sp-body');
  const entries = pages.map(({ name, title, parts }) => {
    const tab = make('button', 'sp-tab', title);
    tab.type = 'button';
    tab.id = `${id}-tab-${name}`;
    tab.setAttribute('role', 'tab');
    tab.setAttribute('aria-controls', `${id}-panel-${name}`);
    const panel = make('div');
    panel.id = `${id}-panel-${name}`;
    panel.setAttribute('role', 'tabpanel');
    panel.setAttribute('aria-labelledby', tab.id);
    panel.append(...parts);
    tab.addEventListener('click', () => select(name));
    tabs.append(tab);
    body.append(panel);
    return { name, tab, panel };
  });
  const select = (chosen: string): void => {
    for (const { name, tab, panel } of entries) {
      tab.setAttribute('aria-selected', String(name === chosen));
      tab.tabIndex = name === chosen ? 0 : -1;
      panel.hidden = name !== chosen;
    }
    body.scrollTop = 0;
    onSelect(chosen);
  };
  tabs.addEventListener('keydown', (event) => {
    const key = readingKey(event.key);
    const step = key === 'ArrowRight' ? 1 : key === 'ArrowLeft' ? -1 : 0;
    if (step === 0) return;
    event.preventDefault();
    const next = entries[(entries.findIndex(({ tab }) => tab === document.activeElement) + step + entries.length) % entries.length];
    select(next.name);
    next.tab.focus();
  });
  select(entries[0].name);
  return { parts: [tabs, body], select };
}

export function checkField(options: { label: string; onChange(on: boolean): void }): Field<boolean> {
  const element = make('label', 'sp-check');
  const input = make('input');
  input.type = 'checkbox';
  input.addEventListener('change', () => options.onChange(input.checked));
  element.append(input, make('span', '', options.label));
  return { element, set: (on) => { input.checked = on; } };
}

/** A color with the palette of the toolbar. `none` is the first choice of the palette. */
export function colorField(options: { label: string; none?: string; onChange(color: string | null): void }): Field<string | null> {
  const host = make('span', 'drop-down sp-color');
  const button = make('button', 'sp-input');
  button.type = 'button';
  button.setAttribute('aria-haspopup', 'true');
  button.setAttribute('aria-expanded', 'false');
  const sample = make('span', 'sp-swatch');
  const name = make('span', 'sp-color-name');
  button.append(sample, name, make('span', 'tb-arrow'));
  const panel = make('div', 'dd-panel sb-palette');
  panel.id = nextId();
  button.setAttribute('aria-controls', panel.id);
  const picker = make('input');
  picker.type = 'color';
  picker.tabIndex = -1;
  panel.append(picker);
  host.append(button, panel);
  const menu = new DropDown(host);
  fillPalette(panel, picker, {
    colors: TEXT_COLORS,
    plain: { label: options.none ?? t('ui.pagePanel.color.black'), color: options.none ? '' : '#000000' },
    onPick: (color) => { menu.close(); options.onChange(color || null); },
  });
  const element = labelled(options.label, button, host);
  return {
    element,
    set: (color) => {
      sample.style.background = color ?? '';
      sample.classList.toggle('sp-no-color', !color);
      name.textContent = color ? color.toUpperCase() : options.none ?? '';
      if (color) picker.value = color;
    },
  };
}
