import test, { beforeEach } from 'node:test';
import assert from 'node:assert/strict';

const store = new Map<string, string>();
Object.defineProperty(globalThis, 'sessionStorage', {
  configurable: true,
  value: {
    getItem: (key: string) => store.get(key) ?? null,
    setItem: (key: string, value: string) => { store.set(key, value); },
    removeItem: (key: string) => { store.delete(key); },
  },
});

const { keepDocumentForRestart, takeDocumentOfRestart } = await import('../src/recent/document-of-restart.ts');
const { addRecentDoc, clearRecentDocs } = await import('../src/recent/recent-store.ts');

function fileHandle(name: string, permission: { state: 'granted' | 'prompt' } = { state: 'granted' }) {
  const handle = {
    name,
    getFile: async () => new File(['x'], name),
    createWritable: async () => { throw new Error('not used'); },
    isSameEntry: async (other: unknown) => other === handle,
    queryPermission: async () => permission.state,
    requestPermission: async () => { throw new Error('the start must not ask'); },
  };
  return handle;
}

async function open(handle: ReturnType<typeof fileHandle>) {
  await addRecentDoc({ fileName: handle.name, sourceFormat: 'hwp', handle });
  return handle;
}

beforeEach(async () => {
  store.clear();
  await clearRecentDocs();
});

test('the file of the document opens again one time', async () => {
  const document = await open(fileHandle('report.hwp'));
  await open(fileHandle('other.hwp'));
  await keepDocumentForRestart(document);
  assert.equal(await takeDocumentOfRestart(), document);
  assert.equal(await takeDocumentOfRestart(), null, 'a later start does not open it');
});

test('a document without a file, an imported PDF and an unknown file do not open again', async () => {
  await keepDocumentForRestart(null);
  await keepDocumentForRestart(await open(fileHandle('report.pdf')));
  await keepDocumentForRestart(fileHandle('not-in-the-list.hwp'));
  assert.equal(store.size, 0);
  assert.equal(await takeDocumentOfRestart(), null);
});

test('the start never asks for a permission', async () => {
  const permission: { state: 'granted' | 'prompt' } = { state: 'granted' };
  const document = await open(fileHandle('report.hwpx', permission));
  await keepDocumentForRestart(document);
  permission.state = 'prompt';
  assert.equal(await takeDocumentOfRestart(), null);
  await keepDocumentForRestart(document);
  assert.equal(store.size, 0);
});
