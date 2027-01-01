/** The list of the targets of a cross reference: the search, and the same target after an edit. */
import test from 'node:test';
import assert from 'node:assert/strict';

import { findTargets, sameTarget } from '../src/core/reference-list.ts';
import type { ReferenceTarget } from '../src/core/references.ts';

const target = (para: number, number: string, text: string, kind: ReferenceTarget['kind'] = 'heading'): ReferenceTarget => ({
  kind, place: { section: 0, para, cellPath: [] }, control: null, level: 1, number, text, page: 1, contents: ['page'],
});

test('the search finds the number and the text, with or without spaces', () => {
  const all = [target(0, '1.', '사업 추진 배경'), target(4, '2.', 'Project Plan'), target(5, '2', '사업 예산', 'table')];
  const texts = (query: string): string[] => findTargets(all, 'heading', query).map(({ text }) => text);
  assert.deepEqual(texts(''), ['사업 추진 배경', 'Project Plan']);
  assert.deepEqual(texts('추진배경'), ['사업 추진 배경']);
  assert.deepEqual(texts('1. 사업'), ['사업 추진 배경']);
  assert.deepEqual(texts(' project plan '), ['Project Plan']);
  assert.deepEqual(texts('예산'), [], 'a table is not in the list of the headings');
});

test('the chosen target is found again after an edit', () => {
  const chosen = target(4, '2.', 'Plan');
  const find = (...now: ReferenceTarget[]): number | undefined => sameTarget(now, chosen)?.place.para;
  assert.equal(find(target(0, '1.', 'Plan'), target(4, '2.', 'Plan')), 4, 'the same place');
  assert.equal(find(target(0, '1.', 'New'), target(5, '3.', 'Plan')), 5, 'a heading came before it');
  assert.equal(find(target(1, '1.', 'Plan'), target(5, '2.', 'Plan')), 5, 'the number decides between two with the same text');
  assert.equal(find(target(1, '1.', 'Plan'), target(5, '3.', 'Plan')), undefined, 'two can be the right one');
  assert.equal(find(target(4, '2.', 'Other')), undefined, 'another heading is at the place');
  assert.equal(find(target(4, '2.', 'Plan', 'table')), undefined);
});
