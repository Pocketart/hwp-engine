/** The list of all results in the panel at the right: the text around a result, its place, and the change of one of them. */
import test from 'node:test';
import assert from 'node:assert/strict';

import type { WasmBridge } from '../src/core/wasm-bridge';
import { excerptOf, findAll, lastFind, replaceHit, samePlace } from '../src/core/find-text.ts';

const { options } = lastFind;

/** A document of paragraphs, and one paragraph in a table in a table. */
function documentOf(paragraphs: string[], nested: string) {
  const path = [{ controlIndex: 0, cellIndex: 1, cellParaIndex: 0 }, { controlIndex: 0, cellIndex: 2, cellParaIndex: 0 }];
  const texts = { body: [...paragraphs], nested };
  const splice = (text: string, at: number, remove: number, insert: string) => text.slice(0, at) + insert + text.slice(at + remove);
  const places = (text: string, query: string) => [...text.matchAll(new RegExp(query, 'g'))].map((match) => match.index);
  const wasm = {
    findAll: (query: string) => [
      ...texts.body.flatMap((text, para) => places(text, query).map((charOffset) => ({ sec: 0, para, charOffset, length: query.length }))),
      ...places(texts.nested, query).map((charOffset) => ({ sec: 0, para: 9, charOffset, length: query.length, cellPath: path })),
    ],
    getTextRange: (_: number, para: number, start: number, count: number) => texts.body[para].slice(start, start + count),
    getTextInCellByPath: (_: number, _para: number, place: string, start: number, count: number) => {
      assert.deepEqual(JSON.parse(place), path);
      return texts.nested.slice(start, start + count);
    },
    replaceText: (_: number, para: number, at: number, length: number, text: string) => { texts.body[para] = splice(texts.body[para], at, length, text); },
    insertTextInCellByPath: (_: number, _para: number, _place: string, at: number, text: string) => { texts.nested = splice(texts.nested, at, 0, text); },
    deleteTextInCellByPath: (_: number, _para: number, _place: string, at: number, count: number) => { texts.nested = splice(texts.nested, at, count, ''); },
  };
  return { texts, wasm: wasm as unknown as WasmBridge };
}

test('a result shows the text around it', () => {
  const { wasm } = documentOf(['가'.repeat(40) + '계획' + '나'.repeat(90)], '');
  const [hit] = findAll(wasm, '계획', options);
  const [before, found, after] = excerptOf(wasm, hit, '계획');
  assert.deepEqual([before, found, after], ['…' + '가'.repeat(24), '계획', '나'.repeat(60)]);
});

test('one result changes, also in a table in a table', () => {
  const { texts, wasm } = documentOf(['계획 계획서 계획'], '계획 / 계획');
  const hits = findAll(wasm, '계획', options);
  for (const at of [4, 1]) replaceHit(wasm, hits[at], '긴 계획안');
  assert.deepEqual(texts, { body: ['계획 긴 계획안서 계획'], nested: '계획 / 긴 계획안' });
});

test('two results are at the same place only in the same paragraph', () => {
  const { wasm } = documentOf(['계획 계획', '계획'], '계획');
  const [first, second, other, nested] = findAll(wasm, '계획', options);
  assert.deepEqual([samePlace(first, second), samePlace(first, other), samePlace(first, nested)], [true, false, false]);
});
