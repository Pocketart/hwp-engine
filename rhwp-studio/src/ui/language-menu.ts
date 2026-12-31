/**
 * The two lists of languages that a user finds without the options: the globe in the top bar, and Tools > Language.
 *
 * The first item follows the system. Each other item is a language under its own name, and the current choice has a mark.
 */
import type { CommandDispatcher } from '@/command/dispatcher';
import { DropDown } from './drop-down.ts';
import { chosenLanguage, languageChoices } from './language-setting.ts';

function item(className: string, icon: string, label: string, value: string, name: string): HTMLElement {
  const element = document.createElement(className === 'dd-item' ? 'button' : 'div');
  if (element instanceof HTMLButtonElement) element.type = 'button';
  element.className = className;
  element.setAttribute('role', 'menuitemradio');
  element.dataset.cmd = 'tool:language';
  element.dataset.language = value;
  if (value !== 'system') element.lang = value;
  const mark = document.createElement('span');
  mark.className = icon;
  mark.setAttribute('aria-hidden', 'true');
  const text = document.createElement('span');
  text.className = label;
  text.textContent = name;
  element.append(mark, text);
  return element;
}

/** Returns the function that marks the current choice again. The options can change it. */
export function initLanguageMenu(dispatcher: Pick<CommandDispatcher, 'dispatch'>): () => void {
  const lists: HTMLElement[] = [];
  const fill = (list: HTMLElement, line: string, make: (value: string, name: string) => HTMLElement) => {
    const items = languageChoices().map(({ value, label }) => make(value, label));
    const separator = document.createElement('div');
    separator.className = line;
    separator.setAttribute('role', 'separator');
    list.replaceChildren(items[0], separator, ...items.slice(1));
    lists.push(list);
  };
  const mark = () => {
    const current = chosenLanguage();
    for (const element of lists.flatMap((list) => [...list.querySelectorAll<HTMLElement>('[data-language]')])) {
      const active = element.dataset.language === current;
      element.classList.toggle('active', active);
      element.setAttribute('aria-checked', String(active));
    }
  };

  const submenu = document.querySelector<HTMLElement>('#language-menu > .md-sub-panel');
  if (submenu) fill(submenu, 'md-sep', (value, name) => item('md-item', 'md-icon', 'md-label', value, name));

  const host = document.getElementById('language-switch');
  if (host) {
    const list = new DropDown(host);
    fill(list.panel, 'dd-sep', (value, name) => {
      const element = item('dd-item', 'icon icon-check', 'dd-label', value, name);
      element.dataset.closes = '';
      return element;
    });
    list.onOpen = mark;
    list.panel.addEventListener('mousedown', (event) => event.preventDefault()); // the text keeps the focus
    list.panel.addEventListener('click', (event) => {
      const language = (event.target as Element).closest<HTMLElement>('[data-language]')?.dataset.language;
      if (language) dispatcher.dispatch('tool:language', { language });
    });
  }
  mark();
  return mark;
}
