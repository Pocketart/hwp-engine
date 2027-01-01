import test from 'node:test';
import assert from 'node:assert/strict';
import { CanvasFontResolutions } from '../src/core/canvas-font-resolutions.ts';
import { fontPolicyChanged, fontPolicyRevision } from '../src/core/font-policy.ts';
import { setDocumentFontSubstitutions } from '../src/core/font-substitution.ts';
import { clearLoadedLocalFontFaces, registerLoadedLocalFontFace } from '../src/core/font-loader.ts';
import { resetLocalFontsForTests, setHostFontProvider } from '../src/core/local-fonts.ts';

test('many paints resolve each CSS font one time, and size and style stay apart', () => {
  const calls: string[] = [];
  const fonts = new CanvasFontResolutions(font => { calls.push(font); return `${font}, serif`; });
  const regular = '12px "함초롬바탕"';
  const bold = 'bold 12px "함초롬바탕"';
  for (let paint = 0; paint < 50; paint++) {
    assert.equal(fonts.resolve(regular), `${regular}, serif`);
    assert.equal(fonts.resolve(bold), `${bold}, serif`);
  }
  assert.deepEqual(calls, [regular, bold]);
});

test('a change of the font policy gives new answers', () => {
  let family = 'first';
  const fonts = new CanvasFontResolutions(() => family);
  assert.equal(fonts.resolve('font'), 'first');
  family = 'second';
  fontPolicyChanged();
  assert.equal(fonts.resolve('font'), 'second');
});

test('each font session of a host has its own answers', () => {
  const host = { name: 'host' };
  let session: object | null = null;
  const fonts = new CanvasFontResolutions(() => session === host ? 'host face' : 'page face', () => session);
  assert.equal(fonts.resolve('font'), 'page face');
  session = host;
  assert.equal(fonts.resolve('font'), 'host face');
  session = null;
  assert.equal(fonts.resolve('font'), 'page face');
});

test('each change of the fonts is a change of the policy', async () => {
  const changes = async (change: () => unknown): Promise<boolean> => {
    const before = fontPolicyRevision();
    await change();
    return fontPolicyRevision() !== before;
  };
  const added = new Set<unknown>();
  const globals = globalThis as { document?: unknown };
  const before = globals.document;
  globals.document = { fonts: { add: (face: unknown) => added.add(face), delete: (face: unknown) => added.delete(face) } };
  try {
    const face = { status: 'loaded', family: '"Test Face"' } as FontFace;
    assert.ok(await changes(() => setDocumentFontSubstitutions([['가는체', '바탕']])), 'the substitutions of a document');
    assert.ok(await changes(() => registerLoadedLocalFontFace(face)), 'a loaded font of the computer');
    assert.ok(await changes(() => clearLoadedLocalFontFaces()), 'the fonts of the computer are forgotten');
    assert.ok(await changes(() => resetLocalFontsForTests()), 'the list of the fonts of the computer');
    assert.ok(await changes(() => setHostFontProvider({
      getSnapshot: async () => ({ revision: '1', faces: [] }), readFace: async () => null, subscribe: () => () => {},
    })), 'the fonts of a host');
    assert.ok(await changes(() => setHostFontProvider(null)), 'the host is gone');
  } finally {
    setDocumentFontSubstitutions(undefined);
    globals.document = before;
  }
});
