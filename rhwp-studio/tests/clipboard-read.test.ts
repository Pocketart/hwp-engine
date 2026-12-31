import test from 'node:test';
import assert from 'node:assert/strict';

import { readClipboardAsPaste } from '../src/engine/clipboard-read.ts';

/** Node has no `DataTransfer` and no `ClipboardEvent`. These keep what the code puts in. */
class Transfer {
  texts: Record<string, string> = {};
  files: File[] = [];
  items = { add: (file: File) => { this.files.push(file); } };
  setData(type: string, text: string) { this.texts[type] = text; }
}
class PasteEvent {
  type: string;
  clipboardData: Transfer;
  constructor(type: string, { clipboardData }: { clipboardData: Transfer }) {
    this.type = type;
    this.clipboardData = clipboardData;
  }
}
Object.assign(globalThis, { DataTransfer: Transfer, ClipboardEvent: PasteEvent });

/** Chrome removes the comments from the HTML if the page does not ask for all of it. */
const clipboard = (...items: Record<string, string>[]) => ({
  read: async (options?: { unsanitized?: string[] }) => items.map((item) => ({
    types: Object.keys(item),
    getType: async (type: string) => new Blob(
      [options?.unsanitized?.includes(type) ? item[type] : item[type].replace(/<!--.*?-->/g, '')], { type },
    ),
  })),
}) as unknown as Clipboard;

test('the paste command gives the texts and the pictures of the clipboard', async () => {
  const event = await readClipboardAsPaste(clipboard(
    { 'text/plain': 'a', 'text/html': '<!--mark--><b>a</b>', 'web application/x-other': 'x' }, { 'image/png': 'PNG' },
  )) as unknown as PasteEvent;
  assert.equal(event.type, 'paste');
  assert.deepEqual(event.clipboardData.texts, { 'text/plain': 'a', 'text/html': '<!--mark--><b>a</b>' });
  assert.deepEqual(event.clipboardData.files.map((file) => [file.name, file.type]), [['image.png', 'image/png']]);
});

test('the paste command reports a clipboard that the user does not permit to read', async () => {
  const blocked = { read: async () => { throw new DOMException('blocked', 'NotAllowedError'); } } as unknown as Clipboard;
  await assert.rejects(readClipboardAsPaste(blocked), { name: 'NotAllowedError' });
});
