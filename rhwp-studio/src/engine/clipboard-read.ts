/** Reads the clipboard of the system for a paste command. A web page can not start the paste of the browser itself. */

/** The types that a paste uses. A web page gets a copied picture always as PNG. */
const TEXT_TYPES = ['text/html', 'text/plain'];
/** Chrome removes comments and styles from the HTML without this. The comment tells that the text is from this editor. */
const READ_OPTIONS = { unsanitized: ['text/html'] };
type ReadsUnsanitized = { read(options: typeof READ_OPTIONS): Promise<ClipboardItems> };

/** The event of a paste with the content of the clipboard. It throws an error if the user does not permit to read it. */
export async function readClipboardAsPaste(clipboard: Clipboard): Promise<ClipboardEvent> {
  const data = new DataTransfer();
  for (const item of await (clipboard as ReadsUnsanitized).read(READ_OPTIONS)) {
    for (const type of item.types) {
      if (TEXT_TYPES.includes(type)) {
        data.setData(type, await (await item.getType(type)).text());
      } else if (type.startsWith('image/')) {
        const extension = type.split('/')[1].replace('jpeg', 'jpg');
        data.items.add(new File([await item.getType(type)], `image.${extension}`, { type }));
      }
    }
  }
  return new ClipboardEvent('paste', { clipboardData: data, cancelable: true });
}
