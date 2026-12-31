/**
 * Opens the document again after a restart of the editor, for example for a new language of the interface.
 *
 * Only a file of the computer comes back, from its entry in the list of recent documents. The editor reads the file itself
 * again, so no copy can be old. A PDF does not come back, because its import makes a new document. If the browser does not
 * let the editor read the file without a question, the editor starts without the document.
 */
import type { FileSystemFileHandleLike } from '../command/file-system-access.ts';
import { listRecentDocs } from './recent-store.ts';

/** This storage belongs to the tab, so another tab does not open the document. */
const KEY = 'rhwp-document-of-restart';

async function mayRead(handle: FileSystemFileHandleLike): Promise<boolean> {
  // A handle without this question is a file that belongs to the page.
  return !handle.queryPermission || await handle.queryPermission({ mode: 'read' }) === 'granted';
}

/** Call it before the restart, after the user saved or discarded the changes. */
export async function keepDocumentForRestart(handle: FileSystemFileHandleLike | null): Promise<void> {
  try {
    if (!handle || !/\.(hwpx?|hml)$/i.test(handle.name) || !await mayRead(handle)) return;
    for (const recent of await listRecentDocs()) {
      if (!await recent.handle?.isSameEntry?.(handle)) continue;
      sessionStorage.setItem(KEY, recent.id);
      return;
    }
  } catch (error) {
    console.warn('[restart] The document does not open again:', error);
  }
}

/** The file to open at the start. It is there only one time. */
export async function takeDocumentOfRestart(): Promise<FileSystemFileHandleLike | null> {
  try {
    const id = sessionStorage.getItem(KEY);
    if (!id) return null;
    sessionStorage.removeItem(KEY);
    const handle = (await listRecentDocs()).find((recent) => recent.id === id)?.handle;
    return handle && await mayRead(handle) ? handle : null;
  } catch {
    return null;
  }
}
