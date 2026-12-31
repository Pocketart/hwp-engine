import './support/korean-system.ts';
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describeFailure, describeOpenFailure, openFailureReason, UserError } from '../src/core/user-error.ts';
import { t } from '../src/i18n/index.ts';

const engine = (path: string) => readFileSync(join(import.meta.dirname, '../../src', path), 'utf8');

test('a failure names the action, and the text of the engine goes only to the console', (context) => {
  const logged = context.mock.method(console, 'error', () => {});
  assert.equal(describeFailure('The table was not made.', new Error('렌더링 오류: 7')), 'The table was not made.');
  assert.match(String(logged.mock.calls[0].arguments[1]), /렌더링 오류: 7/);
  assert.equal(describeFailure('The table was not made.', new UserError('Select a cell.')), 'The table was not made.\nSelect a cell.');
});

test('a document that does not open has a reason that helps the user', (context) => {
  context.mock.method(console, 'error', () => {});
  const reasons: [string, string][] = [
    ['유효하지 않은 파일: 지원하지 않는 포맷입니다: Fasoo. 오류코드: DRM_PROTECTED. …', t('error.open.drm')],
    ['유효하지 않은 파일: 지원하지 않는 포맷입니다: 빈 파일. 오류코드: EMPTY_FILE. …', t('error.open.empty')],
    ['유효하지 않은 파일: 지원하지 않는 포맷입니다: ?. 오류코드: UNSUPPORTED_FILE_FORMAT. …', t('error.open.format')],
    ['유효하지 않은 파일: HML 오류: 지원하지 않는 HWPML 버전입니다: 1.0', t('error.open.hwpmlVersion', { p1: '1.0' })],
    ['유효하지 않은 파일: CFB 오류: 7', t('error.open.damaged')],
    ['자원 상한 초과: 7', t('error.open.tooLarge')],
    ['HTTP 404: Not Found', t('error.open.download')],
    ['렌더링 오류: 7', ''],
  ];
  for (const [text, reason] of reasons) assert.equal(openFailureReason(new Error(text)), reason, text);
  assert.equal(describeOpenFailure('렌더링 오류: 7'), t('error.open.failed'));
  assert.equal(describeOpenFailure(new Error('자원 상한 초과: 7')), `${t('error.open.failed')}\n${t('error.open.tooLarge')}`);
});

test('the engine still has the codes and the words that give the reason', () => {
  const parser = engine('parser/mod.rs');
  for (const code of ['DRM_PROTECTED', 'HWPX_DISTRIBUTION_UNSUPPORTED', 'EMPTY_FILE', 'UNSUPPORTED_FILE_FORMAT', 'PDF_IMPORT_DISABLED']) {
    assert.ok(parser.includes(`"${code}"`), code);
  }
  assert.match(parser, /오류코드: \{code\}/);
  assert.match(engine('parser/hml/error.rs'), /HWPML 버전입니다: \{version\}/);
  assert.match(engine('error.rs'), /"유효하지 않은 파일: \{\}"/);
  assert.match(engine('error.rs'), /"자원 상한 초과: \{\}"/);
});
