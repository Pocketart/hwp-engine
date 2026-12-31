import test from 'node:test';
import assert from 'node:assert/strict';
import { createServer } from 'vite';
import type { PictureMenuState } from '../src/engine/picture-context-menu.ts';
import { describePictureFile, pictureNameIn, pictureType } from '../src/core/picture-file.ts';
import type { ContextMenuItem } from '../src/ui/context-menu.ts';
import type { WasmBridge } from '../src/core/wasm-bridge.ts';

const vite = await createServer({ appType: 'custom', logLevel: 'silent', server: { middlewareMode: true, hmr: false } });
const { pictureMenuItems } = await vite.ssrLoadModule('/src/engine/picture-context-menu.ts') as
  typeof import('../src/engine/picture-context-menu.ts');
const { pictureWrap, setPictureWrap } = await vite.ssrLoadModule('/src/engine/picture-wrap.ts') as
  typeof import('../src/engine/picture-wrap.ts');
await vite.close();

const STATE: PictureMenuState = { wrap: 'Square', cropped: false, locked: false, inBody: true };
const flat = (items: ContextMenuItem[]): ContextMenuItem[] => items.flatMap((item) => [item, ...flat(item.items ?? [])]);
const entry = (state: Partial<PictureMenuState>, id: string) => {
  const found = flat(pictureMenuItems({ ...STATE, ...state })).find((item) => item.commandId === id);
  assert.ok(found, id);
  return found;
};
/** The submenu that holds this command. */
const submenu = (state: Partial<PictureMenuState>, id: string) => {
  const found = pictureMenuItems({ ...STATE, ...state }).find((item) => item.items?.some((sub) => sub.commandId === id));
  assert.ok(found, id);
  return found;
};

test('the menu of a picture shows the wrap of the picture', () => {
  for (const wrap of ['InText', 'Square', 'TopAndBottom', 'BehindText', 'InFrontOfText'] as const) {
    const wraps = submenu({ wrap }, 'insert:picture-wrap').items!;
    assert.equal(wraps.length, 5);
    assert.deepEqual(wraps.filter((item) => item.checked).map((item) => item.params?.wrap), [wrap]);
  }
});

test('the menu offers only what the picture permits', () => {
  assert.equal(entry({}, 'insert:picture-crop-reset').disabled, true);
  assert.equal(entry({ cropped: true }, 'insert:picture-crop-reset').disabled, false);
  for (const id of ['insert:picture-crop', 'insert:picture-replace']) {
    assert.equal(entry({}, id).disabled, false, id);
    assert.equal(entry({ locked: true }, id).disabled, true, id);
  }
  assert.equal(submenu({}, 'insert:arrange-front').disabled, false);
  assert.equal(submenu({ wrap: 'InText' }, 'insert:arrange-front').disabled, true);
  assert.equal(submenu({ inBody: false }, 'insert:arrange-front').disabled, true);
  assert.equal(submenu({ locked: true }, 'insert:rotate-cw').disabled, true);
  assert.equal(submenu({ locked: true }, 'insert:picture-wrap').disabled, true);
  assert.equal(entry({ inBody: false }, 'insert:caption-toggle').disabled, true);
});

test('a picture that leaves the text stays at its place on the page', () => {
  let props: Record<string, unknown> = { treatAsChar: true, textWrap: 'TopAndBottom' };
  const wasm = {
    getPictureProperties: () => props,
    setPictureProperties: (_s: number, _p: number, _c: number, change: Record<string, unknown>) => {
      props = { ...props, ...change };
      return { ok: true };
    },
  } as unknown as WasmBridge;
  const ref = { sec: 0, ppi: 0, ci: 0, type: 'image' as const };
  /** In the text at (100, 80). A floating picture with no offset is at (40, 60). */
  const boxOf = () => (props.treatAsChar
    ? { pageIndex: 0, x: 100, y: 80 }
    : { pageIndex: 0, x: 40 + Number(props.horzOffset) / 75, y: 60 + Number(props.vertOffset) / 75 });

  assert.equal(setPictureWrap(wasm, ref, 'InText', boxOf), false, 'nothing to change');
  assert.equal(setPictureWrap(wasm, ref, 'Square', boxOf), true);
  assert.equal(pictureWrap(props), 'Square');
  assert.deepEqual(boxOf(), { pageIndex: 0, x: 100, y: 80 });

  // From one wrap to another one, only the wrap changes.
  const before = props;
  assert.equal(setPictureWrap(wasm, ref, 'BehindText', boxOf), true);
  assert.deepEqual(props, { ...before, textWrap: 'BehindText' });
  assert.equal(setPictureWrap(wasm, ref, 'InText', boxOf), true);
  assert.equal(pictureWrap(props), 'InText');
});

test('the bytes of a picture give its type', () => {
  const bytes = (text: string) => Uint8Array.from(text, (char) => char.charCodeAt(0));
  assert.deepEqual(pictureType(bytes('\x89PNG\r\n')), { ext: 'png', mime: 'image/png' });
  assert.deepEqual(pictureType(bytes('\xff\xd8\xff\xe0')), { ext: 'jpg', mime: 'image/jpeg' });
  assert.deepEqual(pictureType(bytes('RIFF1234WEBP')), { ext: 'webp', mime: 'image/webp' });
  assert.deepEqual(pictureType(bytes('')), { ext: 'bin', mime: 'application/octet-stream' });
});

test('the description of a new picture has the name of its file', () => {
  const file = { data: new Uint8Array(), name: 'plan of a house.v2.png', ext: 'png', naturalWidth: 300, naturalHeight: 200 };
  assert.equal(pictureNameIn(describePictureFile(file)), 'plan of a house.v2');
  assert.equal(pictureNameIn('그림입니다.\r\n원본 그림의 이름: C:\\pictures\\logo.jpg\r\n원본 그림의 크기: 가로 10pixel'), 'logo');
  assert.equal(pictureNameIn('A plan of the house'), null);
  assert.equal(pictureNameIn(''), null);
});
