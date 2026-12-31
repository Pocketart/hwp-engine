/**
 * The setting for the language of the interface.
 *
 * `createLanguageSetting()` makes the section of the options. `language-menu.ts` has the lists of the top bar and of the
 * menu Tools, which use `switchLanguage()`. The choice is stored at once, and the editor shows the new language after a
 * restart. A restart keeps the open dialogs, the tables of texts and the state of the document simple, because no text
 * changes while they are open.
 */
import { getLocale, LANGUAGES, t, type Locale } from '../i18n/index.ts';
import { readStoredLocale, resolveLocale, storeLocale, systemLanguages } from '../i18n/resolve.ts';
import { showToast } from './toast.ts';

/** `system` follows the language of the system. */
export type LanguageChoice = Locale | 'system';

let restart: (() => Promise<boolean>) | null = null;

/**
 * The program gives the function that starts the editor again. It returns false if the user keeps the open document.
 * Without this function, the setting has no button for a restart.
 */
export function setLanguageRestart(action: () => Promise<boolean>): void {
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

/** Shows the interface in another language at once. If the user keeps the open document, the former choice stays. */
export async function switchLanguage(choice: LanguageChoice): Promise<void> {
  const former = chosenLanguage();
  if (!chooseLanguage(choice)) return;
  if (!restart) showToast({ message: t('dialog.language.note'), durationMs: 5000 });
  else if (!await restart()) chooseLanguage(former);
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
  button.addEventListener('click', () => void restart?.());

  select.addEventListener('change', () => {
    const changes = chooseLanguage(select.value as LanguageChoice);
    note.textContent = !changes ? ''
      : restart ? `${t('dialog.language.note')} ${t('dialog.language.restartHelp')}` : t('dialog.language.note');
    button.hidden = !changes || !restart;
  });

  section.append(title, select, note, button);
  return section;
}
