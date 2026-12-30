// Loads the editor classes and the real engine in Node, for the scripts `*.runner.mjs`.
import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { pathToFileURL, fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '../..');
const src = join(root, 'src');
export const repo = join(root, '..');
registerHooks({ resolve(specifier, context, next) {
  if (specifier.endsWith('.json')) return next(specifier, context);
  if (specifier === '@wasm/rhwp.js') return { url: pathToFileURL(join(repo, 'pkg/rhwp.js')).href, shortCircuit: true };
  if (specifier.startsWith('@/')) return { url: pathToFileURL(join(src, specifier.slice(2) + '.ts')).href, shortCircuit: true };
  if (/^\.\.?\//.test(specifier) && !/\.[cm]?[tj]s$/.test(specifier)) {
    return { url: new URL(specifier + '.ts', context.parentURL).href, shortCircuit: true };
  }
  return next(specifier, context);
} });

export const { initSync, HwpDocument } = await import(pathToFileURL(join(repo, 'pkg/rhwp.js')));
initSync({ module: readFileSync(join(repo, 'pkg/rhwp_bg.wasm')) });
export const studio = file => import(pathToFileURL(join(src, file)));
const { WasmBridge } = await studio('core/wasm-bridge.ts');

/** Opens a file of the repository. Without a file, it makes a blank document. */
export function openDocument(file) {
  const wasm = new WasmBridge();
  if (file) {
    wasm.doc = new HwpDocument(readFileSync(join(repo, file)));
  } else {
    wasm.doc = HwpDocument.createEmpty();
    wasm.doc.createBlankDocument();
  }
  return wasm;
}

/** A blank document with one body paragraph for each text. */
export function documentWith(...texts) {
  const wasm = openDocument();
  texts.forEach((text, para) => {
    if (para > 0) wasm.splitParagraph(0, para - 1, wasm.getParagraphLength(0, para - 1));
    if (text) wasm.insertText(0, para, 0, text);
  });
  return wasm;
}

export const at = (charOffset, paragraphIndex = 0) => ({ sectionIndex: 0, paragraphIndex, charOffset });

export const textOf = (wasm, para = 0) => wasm.getTextRange(0, para, 0, wasm.getParagraphLength(0, para));

/** The text of a body paragraph. Each inline object is a `*`. */
export function textWithObjects(wasm, para = 0) {
  const length = wasm.getParagraphLength(0, para, true);
  let result = '';
  for (let caret = 0; caret < length; caret++) {
    const from = wasm.textOffsetAtCaret(0, para, caret);
    result += wasm.textOffsetAtCaret(0, para, caret + 1) > from ? wasm.getTextRange(0, para, from, 1) : '*';
  }
  return result;
}

/** All pages, for a comparison before and after. */
export const pagesOf = wasm => Array.from({ length: wasm.pageCount }, (_, page) => wasm.doc.renderPageSvg(page));

/** Compares pages and names the first difference. A full dump of the pages is not readable. */
export function assertSamePages(actual, expected, message) {
  const [a, b] = [actual, expected].map(pages => pages.join('\n').split('\n'));
  const line = b.findIndex((text, i) => text !== a[i]);
  if (a.length === b.length && line < 0) return;
  assert.fail(`${message}: ${actual.length} pages, expected ${expected.length}\n${a[line]}\n${b[line]}`.replace(/font-family="[^"]*"/g, ''));
}
