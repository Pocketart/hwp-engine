/** The headings of the outline panel: which lines are headings, and their levels. */
import test from 'node:test';
import assert from 'node:assert/strict';
import {
  findHeadings, firstLevels, headingAt, outlineRows, readHeading, readOutline, type Heading, type OutlineSource,
} from '../src/view/document-outline.ts';

const lines = (texts: string[]) => texts.map((text, paragraph) => ({ section: 0, paragraph, text }));
const levels = (texts: string[]) => findHeadings(lines(texts)).map(({ level, number, title }) => `${level} ${number} ${title}`.replace(/\s+/g, ' ').trim());
const heading = (level: number, title: string, paragraph: number): Heading => ({ level, number: '', title, page: paragraph + 1, section: 0, paragraph });

test('chapters, sections and numbers have their levels', () => {
  assert.deepEqual(levels(['제1장 기본계획의 구성', '제1절 계획의 개요', '1. 배경 및 목적', '본문입니다.', '2. 계획의 성격', '가. 법정계획', '제2절 기간', '제2장 기초조사', '제1절 조사개요']), [
    '1 제1장 기본계획의 구성', '2 제1절 계획의 개요', '3 1. 배경 및 목적', '3 2. 계획의 성격', '4 가. 법정계획', '2 제2절 기간', '1 제2장 기초조사', '2 제1절 조사개요',
  ]);
});

test('the signs of a notice have the levels of their first use', () => {
  assert.deepEqual(levels(['Ⅰ. 사업 개요', '□ 사업목적 : 참신한 아이디어 발굴·보육을 통해 혁신 인재의 성장 및 창업을 촉진', '□ 지원대상 : 소상공인', 'Ⅱ. 신청', '□ 신청 자격']), [
    '1 Ⅰ. 사업 개요', '2 사업목적', '2 지원대상', '1 Ⅱ. 신청', '2 신청 자격',
  ]);
  assert.deepEqual(levels(['1. 강한 소상공인', '□ 사업개요', '2-1. 유망기업 성장지원', '□ 사업개요', '3. 크라우드 펀딩']), [
    '1 1. 강한 소상공인', '2 사업개요', '2 2-1. 유망기업 성장지원', '3 사업개요', '1 3. 크라우드 펀딩',
  ]);
});

test('a title in a small table is a heading of the first level', () => {
  const found = findHeadings([
    { section: 0, paragraph: 0, text: '1  모집 개요', table: true },
    { section: 0, paragraph: 1, text: '□ 신청 자격' },
    { section: 0, paragraph: 2, text: '구분 기존 수정', table: true },
    { section: 0, paragraph: 3, text: '2  신청 방법', table: true },
  ]);
  assert.deepEqual(found.map(({ level, number, title, paragraph }) => [level, number, title, paragraph]), [[1, '1', '모집 개요', 0], [2, '', '신청 자격', 1], [1, '2', '신청 방법', 3]]);
});

test('text, dates, sentences and the table of contents are not headings', () => {
  for (const text of ['', '본문입니다.', '2013. 08', '12. 24.까지 신청', '1.5배 늘어난다', '제1장 기본계획의 구성\t3', '제2절 계획 ········ 5', '1. 신청서를 기한 안에 제출한다.', `1. ${'긴 문장 '.repeat(20)}`, '1.', '□']) {
    assert.equal(readHeading(text), null, text);
  }
  assert.equal(readHeading('1  모집 개요'), null, 'only a table can have a number without a point');
  assert.deepEqual(readHeading('\u{f02b2} 책임 멘토관리')?.number, '2', 'the small signs of a private font become numbers');
  assert.equal(readHeading('[별지 04] 사업비 사용계획')?.kind, 'annex');
});

test('the outline of the engine goes before the signs of the text', () => {
  const texts = ['1. 개요', '본문', '2. 끝'];
  const source = (outline: Heading[]): OutlineSource => ({
    getOutlineNavigation: () => outline,
    getSectionCount: () => 1,
    getParagraphCount: () => texts.length,
    getParagraphLength: (_, paragraph) => texts[paragraph].length,
    getTextRange: (_, paragraph) => texts[paragraph],
    getControlTextPositions: () => [],
    getTableDimensions: () => { throw new Error('not a table'); },
    getTextInCell: () => '',
    getPageOfPosition: (_, paragraph) => ({ ok: true, page: paragraph }),
  });
  assert.deepEqual(readOutline(source([])), { found: true, headings: [
    { level: 1, number: '1.', title: '개요', page: 1, section: 0, paragraph: 0 }, { level: 1, number: '2.', title: '끝', page: 3, section: 0, paragraph: 2 },
  ] });
  assert.deepEqual(readOutline(source([heading(1, '개요 문단', 1)])), { found: false, headings: [heading(1, '개요 문단', 1)] });
});

test('a long outline starts with its first levels, and remembers what a person opens', () => {
  const long = Array.from({ length: 20 }, (_, chapter) => [heading(1, `장 ${chapter}`, chapter * 10),
    ...Array.from({ length: 9 }, (__, part) => heading(2, '사업개요', chapter * 10 + part + 1))]).flat();
  assert.equal(firstLevels(long), 1);
  assert.equal(firstLevels(long.slice(0, 40)), 2);
  assert.equal(outlineRows(long, new Map()).length, 20);
  const rows = outlineRows(long, new Map([[' 장 1#1', true]]));
  assert.equal(rows.length, 29);
  assert.equal(new Set(rows.map((row) => row.key)).size, 29, 'a title that comes again has a key of its own');
  assert.deepEqual(rows.slice(0, 3).map((row) => [row.hasChildren, row.open]), [[true, false], [true, true], [false, false]]);
});

test('a place in the text belongs to the last heading before it', () => {
  const headings = [heading(1, 'a', 3), heading(1, 'b', 8), { ...heading(1, 'c', 2), section: 1 }];
  assert.deepEqual([[0, 0], [0, 3], [0, 7], [0, 9], [1, 1], [1, 2]].map(([section, paragraph]) => headingAt(headings, section, paragraph)), [-1, 0, 0, 1, 1, 2]);
  assert.equal(headingAt([], 0, 0), -1);
});
