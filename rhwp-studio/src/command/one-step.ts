/** A change of the document by a command: one step of undo, and a message if the engine refuses it. */
import type { CommandServices } from './types';
import type { DocumentPosition } from '@/core/types';
import type { WasmBridge } from '@/core/wasm-bridge';
import { showCommandFailure } from '@/ui/failure-toast';

/** `operation` returns the new place of the caret, or null if it changed nothing. */
export function oneStep(services: CommandServices, actionId: string, label: string, operation: (wasm: WasmBridge) => DocumentPosition | null): void {
  const ih = services.getInputHandler();
  if (!ih) return;
  const { cursor } = ih as unknown as { cursor: { clearSelection(): void } };
  try {
    ih.executeOperation({
      kind: 'snapshot',
      operationType: actionId.split(':')[1],
      operation: (wasm) => {
        const at = operation(wasm);
        // The selected text is away, and its end is no place of the new text.
        if (at) cursor.clearSelection();
        return at;
      },
      meta: { actionId, domain: 'field', refresh: 'full', dirtyScope: 'document' },
    });
  } catch (error) {
    showCommandFailure(label, error);
  }
}
