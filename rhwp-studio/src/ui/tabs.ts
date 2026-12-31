import { readingKey } from './direction.ts';

export interface TabPart {
  id: string;
  title: string;
  panel: HTMLElement;
}

/** The tabs of a dialog, with the look and the keys of a tab list. Put the row above the panels. */
export function tabRow(parts: readonly TabPart[], first: string, onShow: () => void = () => {}): HTMLElement {
  const row = document.createElement('div');
  row.className = 'dialog-tabs';
  row.setAttribute('role', 'tablist');
  const buttons = parts.map((part) => {
    const button = document.createElement('button');
    button.type = 'button';
    button.className = 'dialog-tab';
    button.dataset.tab = part.id;
    button.setAttribute('role', 'tab');
    button.textContent = part.title;
    part.panel.classList.add('dialog-tab-panel');
    part.panel.setAttribute('role', 'tabpanel');
    row.append(button);
    return button;
  });
  const show = (index: number): void => {
    onShow();
    parts.forEach((part, at) => {
      part.panel.classList.toggle('active', at === index);
      buttons[at].classList.toggle('active', at === index);
      buttons[at].setAttribute('aria-selected', String(at === index));
      buttons[at].tabIndex = at === index ? 0 : -1;
    });
  };
  buttons.forEach((button, index) => {
    button.addEventListener('click', () => show(index));
    button.addEventListener('keydown', (event) => {
      const key = readingKey(event.key);
      const step = key === 'ArrowRight' ? 1 : key === 'ArrowLeft' ? -1 : 0;
      if (!step) return;
      event.preventDefault();
      const next = (index + step + buttons.length) % buttons.length;
      show(next);
      buttons[next].focus();
    });
  });
  show(Math.max(0, parts.findIndex((part) => part.id === first)));
  return row;
}
