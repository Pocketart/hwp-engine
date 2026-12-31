/**
 * The setting for the language of the interface.
 *
 * `createLanguageSetting()` makes a section that works alone. Another control can use `languageChoices()` and
 * `chooseLanguage()`. The choice is stored at once, and the editor shows the new language after a restart. A restart keeps
 * the open dialogs, the tables of texts and the state of the document simple, because no text changes while they are open.
 */
import { getLocale, LANGUAGES, t, type Locale } from '../i18n/index.ts';
import { readStoredLocale, resolveLocale, storeLocale, systemLanguages } from '../i18n/resolve.ts';

/** `system` follows the language of the system. */
export type LanguageChoice = Locale | 'system';

let restart: (() => void) | null = null;

/** The program gives the function that starts the editor again. Without it, the setting has no button for a restart. */
export function setLanguageRestart(action: () => void): void {
  restart = action;
}

/** The choices in the order of the list: the system first, then each language under its own name. */
export function languageChoices(): { value: LanguageChoice; label: string }[] {
  const system = resolveLocale({ system: systemLanguages() });
  const name = LANGUAGES.find(({ id }) => id === system)?.name;
  return [
    { value: 'system', label: t('dialog.language.system', { p1: name }) },
    ...LANGUAGES.map(({ id, name }) => ({ value: id, label: name })),
  ];
}

export function chosenLanguage(): LanguageChoice {
  return readStoredLocale() ?? 'system';
}

/** Stores a choice. The result tells whether the editor shows another language after a restart. */
export function chooseLanguage(choice: LanguageChoice): boolean {
  const stored = choice === 'system' ? null : choice;
  storeLocale(stored);
  return resolveLocale({ stored, system: systemLanguages() }) !== getLocale();
}

export function createLanguageSetting(): HTMLElement {
  const section = document.createElement('div');
  section.className = 'dialog-section';

  const title = document.createElement('div');
  title.className = 'dialog-section-title';
  const name = document.createElement('label');
  name.htmlFor = 'opt-language';
  // A person who cannot read the interface finds the setting by the English word.
  name.textContent = getLocale() === 'en' ? t('dialog.language.title') : `${t('dialog.language.title')} (Language)`;

  title.append(name);

  const select = document.createElement('select');
  select.id = name.htmlFor;
  select.className = 'dialog-select';
  for (const { value, label } of languageChoices()) {
    const option = document.createElement('option');
    option.value = value;
    option.textContent = label;
    if (value !== 'system') option.lang = value;
    select.append(option);
  }
  select.value = chosenLanguage();

  const note = document.createElement('p');
  note.className = 'opt-desc';
  note.setAttribute('role', 'status');
  const button = document.createElement('button');
  button.type = 'button';
  button.className = 'dialog-btn';
  button.textContent = t('dialog.language.restart');
  button.hidden = true;
  button.addEventListener('click', () => restart?.());

  select.addEventListener('change', () => {
    const changes = chooseLanguage(select.value as LanguageChoice);
    note.textContent = !changes ? ''
      : restart ? `${t('dialog.language.note')} ${t('dialog.language.restartHelp')}` : t('dialog.language.note');
    button.hidden = !changes || !restart;
  });

  section.append(title, select, note, button);
  return section;
}
