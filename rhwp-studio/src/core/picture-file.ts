/** Picture files: choose one, read its size, and find its type from its bytes. */

export interface PictureFile {
  data: Uint8Array;
  name: string;
  ext: string;
  naturalWidth: number;
  naturalHeight: number;
}

/** Reads a picture. It throws an error if the browser cannot show it. */
export async function readPictureFile(file: File): Promise<PictureFile> {
  const data = new Uint8Array(await file.arrayBuffer());
  const image = new Image();
  const url = URL.createObjectURL(file);
  try {
    image.src = url;
    await image.decode();
  } finally {
    URL.revokeObjectURL(url);
  }
  // A browser gives no type to a file with an unknown name. Then the bytes tell it.
  const ext = file.type ? file.type.split('/')[1].replace('jpeg', 'jpg') : pictureType(data).ext;
  return { data, name: file.name, ext, naturalWidth: image.naturalWidth, naturalHeight: image.naturalHeight };
}

/** Asks the user for a picture. `use` runs only if the user chooses one. */
export function choosePictureFile(use: (file: File) => void): void {
  const input = document.createElement('input');
  input.type = 'file';
  input.accept = 'image/png,image/jpeg,image/gif,image/bmp,image/webp';
  input.onchange = () => {
    const file = input.files?.[0];
    if (file) use(file);
  };
  input.click();
}

const TYPES: [ext: string, mime: string, start: string][] = [
  ['png', 'image/png', '\x89PNG'],
  ['jpg', 'image/jpeg', '\xff\xd8'],
  ['gif', 'image/gif', 'GIF8'],
  ['bmp', 'image/bmp', 'BM'],
  ['webp', 'image/webp', 'RIFF'],
  ['svg', 'image/svg+xml', '<'],
];

/** The extension and the type of a picture, from its first bytes. */
export function pictureType(data: Uint8Array): { ext: string; mime: string } {
  const start = String.fromCharCode(...data.subarray(0, 4));
  const [ext, mime] = TYPES.find(([, , known]) => start.startsWith(known)) ?? ['bin', 'application/octet-stream'];
  return { ext, mime };
}

/** Hancom's program writes this description for a new picture. It has the name of the file. */
const FILE_NAME_LINE = /원본 그림의 이름: *([^\r\n]+)/;

export const describePictureFile = (
  { name, naturalWidth, naturalHeight }: Pick<PictureFile, 'name' | 'naturalWidth' | 'naturalHeight'>,
): string =>
  `그림입니다.\r\n원본 그림의 이름: ${name}\r\n원본 그림의 크기: 가로 ${naturalWidth}pixel, 세로 ${naturalHeight}pixel`;

/** The name of the file, without its folder and its extension, or `null` if the description has no name. */
export function pictureNameIn(description: string): string | null {
  const name = FILE_NAME_LINE.exec(description)?.[1].split(/[\\/]/).pop()?.replace(/\.[^.]*$/, '').trim();
  return name || null;
}
