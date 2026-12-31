/**
 * What the panels at the right have in common. They show the values of the document, and each change is in the document
 * at once. A panel reads the document only while it is open, and one time for each frame.
 */
import type { CommandServices } from '@/command/types';
import type { PluginSidePanelSpec } from '@/plugin/types';

export interface PanelContent {
  parts: readonly HTMLElement[];
  /** Shows the values of the document. It runs only while a document is open. */
  refresh(): void;
  /** Applies a number that a person typed but did not confirm. */
  flush?(): void;
  opened?(): void;
  closed?(): void;
}

export interface LivePanelOptions {
  id: string;
  title: string;
  /** After these events, the panel reads the document again. */
  events: readonly string[];
  build(refresh: () => void): PanelContent;
}

const DOCUMENT_EVENTS = ['document-changed', 'history-jumped', 'document-swapped'];

export function livePanel({ eventBus, getContext }: CommandServices, dispatch: (command: string) => void, options: LivePanelOptions): PluginSidePanelSpec {
  let visible = false;
  let content: PanelContent | undefined;
  let root: HTMLElement;
  let frame = 0;

  const refresh = (): void => {
    if (!visible || !content) return;
    const ready = getContext().hasDocument;
    root.toggleAttribute('inert', !ready);
    if (ready) content.refresh();
  };
  const later = (): void => {
    if (!visible || frame) return;
    frame = requestAnimationFrame(() => { frame = 0; refresh(); });
  };

  return {
    id: options.id,
    title: options.title,
    defaultWidth: 300,
    mount: (container) => {
      root = container;
      root.classList.add('sp-panel');
      content = options.build(refresh);
      root.append(...content.parts);
      // The fields are no part of the text, but undo is for the whole document.
      root.addEventListener('keydown', (event) => {
        if (!(event.metaKey || event.ctrlKey) || event.altKey || !['z', 'y'].includes(event.key.toLowerCase())) return;
        event.preventDefault();
        event.stopPropagation();
        content?.flush?.();
        dispatch(event.key.toLowerCase() === 'y' || event.shiftKey ? 'edit:redo' : 'edit:undo');
      });
      for (const name of new Set([...DOCUMENT_EVENTS, ...options.events])) eventBus.on(name, later);
    },
    onVisibilityChange: (open) => {
      if (!open) content?.flush?.();
      visible = open;
      if (open) { refresh(); content?.opened?.(); } else content?.closed?.();
    },
  };
}
