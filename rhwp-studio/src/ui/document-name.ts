/**
 * The name of the document in the top bar, and if it is saved.
 *
 * A click on the name changes it. The end of the name (.hwp, .hwpx) stays, because it is the format of the file. A
 * browser cannot give a file on the disk a new name. Thus the next save asks for a place, and the old file stays.
 */
import { formatShortcutLabel } from '../engine/navigation-keymap.ts';
import { t } from '../i18n/index.ts';

export interface NamedDocument {
  fileName: string;
  currentFileHandle: unknown;
  readonly isNewDocument: boolean;
  hasLoadedDocument(): boolean;
}

export interface DocumentNameHost {
  document: NamedDocument;
  isDirty(): boolean;
  markDirty(): void;
  /** Returns to the text. */
  leave(): void;
}

/** `name` without letters that a file name cannot have. The end of `current` stays. */
export function renamedFile(current: string, name: string): string {
  const { base, end } = splitFileName(current);
  let next = name.replace(/[\\/:*?"<>|\u0000-\u001f]/g, ' ').replace(/\s+/g, ' ').trim();
  if (end && next.toLowerCase().endsWith(end.toLowerCase())) next = next.slice(0, -end.length).trim();
  next = next.replace(/^[. ]+/, '').replace(/[. ]+$/, '');
  return (next || base) + end;
}

export function splitFileName(fileName: string): { base: string; end: string } {
  const match = /^(.+?)(\.(?:hwpx?|hml|pdf))$/i.exec(fileName);
  return match ? { base: match[1], end: match[2] } : { base: fileName, end: '' };
}

export function initDocumentName(host: DocumentNameHost): { update(): void } | null {
  const bar = document.getElementById('document-bar');
  const input = document.getElementById('document-name-input') as HTMLInputElement | null;
  const state = document.getElementById('document-save-state');
  if (!bar || !input || !state) return null;
  const frame = input.parentElement!;
  const icon = state.querySelector('.icon')!;
  const text = document.getElementById('document-save-text')!;
  const save = document.getElementById('app-save');

  const show = (name: string) => {
    input.value = name;
    frame.dataset.value = name; // the frame has the width of this text
  };
  const update = () => {
    const file = host.document;
    const loaded = file.hasLoadedDocument();
    bar.hidden = !loaded;
    if (!loaded) return;
    if (document.activeElement !== input) show(splitFileName(file.fileName).base);
    const dirty = host.isDirty();
    const status = dirty ? 'unsaved' : file.isNewDocument ? 'new' : 'saved';
    if (state.dataset.state === status) return;
    state.dataset.state = status;
    icon.className = `icon icon-${status === 'saved' ? 'saved' : status === 'new' ? 'file' : 'unsaved'}`;
    text.textContent = t(`ui.documentName.${status}`);
    state.title = formatShortcutLabel(t(`ui.documentName.${status}.tooltip`));
    save?.classList.toggle('primary', dirty);
  };

  const rename = () => {
    const file = host.document;
    const next = renamedFile(file.fileName, input.value);
    if (next !== file.fileName && file.hasLoadedDocument()) {
      file.fileName = next;
      file.currentFileHandle = null;
      host.markDirty();
    }
    show(splitFileName(file.fileName).base);
  };

  input.addEventListener('focus', () => input.select());
  input.addEventListener('input', () => { frame.dataset.value = input.value; });
  input.addEventListener('blur', rename);
  input.addEventListener('keydown', (event) => {
    event.stopPropagation();
    if (event.isComposing) return;
    if (event.key === 'Escape') show(splitFileName(host.document.fileName).base);
    if (event.key === 'Enter' || event.key === 'Escape') {
      event.preventDefault();
      host.leave();
    }
  });
  update();
  return { update };
}
