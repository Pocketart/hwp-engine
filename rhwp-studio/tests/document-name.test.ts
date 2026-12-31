import test from 'node:test';
import assert from 'node:assert/strict';
import { renamedFile, splitFileName } from '../src/ui/document-name.ts';

test('a new name keeps the format of the file', () => {
  assert.equal(renamedFile('보고서.hwp', '제안서'), '제안서.hwp');
  assert.equal(renamedFile('보고서.hwpx', '제안서.hwpx'), '제안서.hwpx');
  assert.equal(renamedFile('보고서.hwp', '제안서 v1.2'), '제안서 v1.2.hwp');
});

test('a name without usable letters changes nothing', () => {
  for (const name of ['', '   ', '...', '//']) assert.equal(renamedFile('보고서.hwp', name), '보고서.hwp', JSON.stringify(name));
});

test('letters that a file name cannot have become a space', () => {
  assert.equal(renamedFile('a.hwp', '2027/1분기: "안"?'), '2027 1분기 안.hwp');
  assert.equal(renamedFile('a.hwp', '..\\..\\etc'), 'etc.hwp');
});

test('only the known formats are the end of a name', () => {
  assert.deepEqual(splitFileName('v1.2 최종.hwpx'), { base: 'v1.2 최종', end: '.hwpx' });
  assert.deepEqual(splitFileName('v1.2 최종'), { base: 'v1.2 최종', end: '' });
});
