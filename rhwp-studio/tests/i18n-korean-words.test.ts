import test from 'node:test';
import assert from 'node:assert/strict';

import ko from '../src/i18n/locales/ko.ts';

/** Words that Hancom's program does not use in its Korean interface, each with the words that it uses. */
const WORDS: [RegExp, string][] = [
  [/굵게/, '진하게'],
  [/미리보기/, '미리 보기'],
  [/그라데이션/, '그러데이션'],
  [/열은 테두리/, '옅은 테두리'],
  [/붙여넣기/, '붙이기'],
  [/다단/, '단'],
  [/(?<!웹 )페이지/, '쪽'],
  [/총 ?쪽수/, '전체 쪽수'],
  [/대소문자 구분/, '대소문자 구별'],
  [/조판부호/, '조판 부호'],
  [/오려두기/, '오려 두기'],
  [/카테고리/, '항목'],
  [/토글/, '적용/해제'],
  [/커맨드/, '명령'],
  [/반전 중심/, '번짐 중심'],
  [/(^|[^ ])무늬(색|모양)|면색/, '무늬 색, 무늬 모양, 면 색'],
];

test('the Korean texts use the words of Hancom\'s program', () => {
  const wrong = Object.entries(ko).flatMap(([key, text]) =>
    WORDS.filter(([word]) => word.test(text)).map(([, right]) => `${key}: "${text}", Hancom: ${right}`));
  assert.deepEqual(wrong, []);
});
