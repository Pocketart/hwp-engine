import test from 'node:test';
import assert from 'node:assert/strict';
import { keepPlaces, movedPosition } from '../src/core/kept-place.ts';

const reader = (paragraphs: string[]) => ({
  getParagraphCount: () => paragraphs.length,
  getHyperlinkContext: ({ para }: { para: number }) => {
    if (paragraphs[para] === undefined) throw new Error('no paragraph');
    return { text: paragraphs[para] };
  },
});
const at = (para: number) => ({ section: 0, para, cellPath: [] });

test('a place moves with its paragraph', () => {
  const text = ['a', 'b', 'c'];
  const find = keepPlaces(reader(text), [at(1)]);
  assert.equal(find(), 0);
  text.push('d');
  assert.equal(find(), 0, 'an edit below changes nothing');
  text.unshift('new');
  text.pop();
  assert.equal(find(), 1);
});

test('a place is away after an edit in its paragraph, or if its paragraph is away', () => {
  const text = ['a', 'b', 'c'];
  const find = keepPlaces(reader(text), [at(1)]);
  text[1] = 'zero b';
  assert.equal(find(), null);
  text.splice(1, 1);
  assert.equal(find(), null);
});

test('two paragraphs with the same text are not clear', () => {
  const text = ['', '', ''];
  const find = keepPlaces(reader(text), [at(1)]);
  text.unshift('');
  assert.equal(find(), null);
});

test('a block needs the text of both ends', () => {
  const text = ['a', 'b', 'c', 'd'];
  const find = keepPlaces(reader(text), [at(1), at(2)]);
  text.unshift('new');
  assert.equal(find(), 1);
  text[3] = 'other';
  assert.equal(find(), null);
});

test('a place in a cell moves with the paragraph of its table', () => {
  const cell = { sectionIndex: 0, paragraphIndex: 0, charOffset: 2, parentParaIndex: 4, controlIndex: 0, cellIndex: 1, cellParaIndex: 0 };
  assert.deepEqual(movedPosition(cell, 2), { ...cell, parentParaIndex: 6 });
  assert.equal(movedPosition({ sectionIndex: 0, paragraphIndex: 3, charOffset: 0 }, 1).paragraphIndex, 4);
});
