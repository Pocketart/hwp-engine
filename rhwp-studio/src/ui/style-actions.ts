/** What a person can do with the styles of a document. The dialog and the panel at the right use the same functions. */
import type { CommandServices } from '@/command/types';
import { StyleEditDialog } from './style-edit-dialog';
import { t } from '../i18n/index.ts';

export interface StyleEntry {
  id: number;
  name: string;
  englishName: string;
  type: number;
  nextStyleId: number;
}

/** Opens the dialog of one style. */
export function editStyle(services: CommandServices, id: number, onSave: () => void): void {
  const style = (services.wasm.getStyleList() as StyleEntry[]).find((one) => one.id === id);
  if (!style) return;
  const dialog = new StyleEditDialog(services.wasm, services.eventBus, 'edit', {
    id: style.id, name: style.name, englishName: style.englishName, type: style.type, nextStyleId: style.nextStyleId,
  }, undefined, services);
  dialog.onSave = onSave;
  dialog.show();
}

/** Opens the dialog of a new style. It starts with the letters and the paragraph of the caret. */
export function addStyle(services: CommandServices, onSave: () => void): void {
  const input = services.getInputHandler();
  let start = {};
  try {
    start = input ? { charProps: input.getCharProperties(), paraProps: input.getParaProperties('spacing') } : {};
  } catch { /* The caret is at a place without a style, for example in a comment. */ }
  const dialog = new StyleEditDialog(services.wasm, services.eventBus, 'add', undefined, start, services);
  dialog.onSave = onSave;
  dialog.show();
}

/** Asks, and deletes a style as one step of undo. Its paragraphs get the first style. Returns false if it stays. */
export function deleteStyle(services: CommandServices, style: Pick<StyleEntry, 'id' | 'name'>): boolean {
  if (style.id === 0) {
    alert(t('dialog.style.handleDelete.message'));
    return false;
  }
  if (!confirm(t('dialog.style.handleDelete.message.x2fd130', { p1: style.name }))) return false;
  const input = services.getInputHandler();
  if (!input) return false;
  try {
    input.executeOperation({
      kind: 'snapshot',
      operationType: 'deleteStyle',
      operation: (wasm) => {
        // Without the error, the undo list gets a step that changes nothing.
        if (!wasm.deleteStyle(style.id)) throw new Error('[styles] The style stays');
        return input.getPosition();
      },
    });
    return true;
  } catch (error) {
    console.warn('[styles]', error);
    return false;
  }
}
