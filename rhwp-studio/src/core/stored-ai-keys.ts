/**
 * The editor had an AI panel, which could keep an API key in this browser. The panel is gone, and with it the button that
 * deleted the key. A key must not stay where no person can see it, so the editor deletes it at the start.
 */
export function deleteStoredAiKeys(
  storage: () => Pick<Storage, 'removeItem'> = () => localStorage,
  databases: () => Pick<IDBFactory, 'deleteDatabase'> = () => indexedDB,
): void {
  // A browser can refuse the access to each of the two. The editor must start all the same.
  try { storage().removeItem('rhwp-ai-settings'); } catch { /* no access, nothing stored */ }
  try { databases().deleteDatabase('rhwp-ai'); } catch { /* no access, nothing stored */ }
}
