import './support/korean-system.ts';
import test from 'node:test';
import assert from 'node:assert/strict';
import { globSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { CommandDispatcher } from '../src/command/dispatcher.ts';
import { CommandRegistry } from '../src/command/registry.ts';
import { StudioCommandError } from '../src/core/command-error.ts';
import { EventBus } from '../src/core/event-bus.ts';
import { describeFailure, describeOpenFailure, describeReason, openFailureReason, UserError } from '../src/core/user-error.ts';
import { describeBookmarkFailure } from '../src/ui/bookmark-dialog.ts';
import { t } from '../src/i18n/index.ts';

const engine = (path: string) => readFileSync(join(import.meta.dirname, '../../src', path), 'utf8');

test('a failure names the action, and the text of the engine goes only to the console', (context) => {
  const logged = context.mock.method(console, 'error', () => {});
  assert.equal(describeFailure('The table was not made.', new Error('렌더링 오류: 7')), 'The table was not made.');
  assert.match(String(logged.mock.calls[0].arguments[1]), /렌더링 오류: 7/);
  assert.equal(describeFailure('The table was not made.', new UserError('Select a cell.')), 'The table was not made.\nSelect a cell.');
});

test('a dialog shows only the reason, also after the editor took the document back', (context) => {
  const logged = context.mock.method(console, 'error', () => {});
  assert.equal(describeReason('The comment was not changed.', new UserError('Enter a text.')), 'Enter a text.');
  assert.equal(logged.mock.callCount(), 0);
  assert.equal(describeReason('The comment was not changed.', new Error('렌더링 오류: 7')), 'The comment was not changed.');
  const report = new Promise<never>(() => {});
  assert.equal(describeReason('The link was not changed.', new StudioCommandError(new UserError('Select text.'), report)), 'Select text.');
  assert.equal(describeReason('The link was not changed.', new StudioCommandError('범위 초과', report)), 'The link was not changed.');
});

test('a bookmark with a name that is not free has a reason', (context) => {
  context.mock.method(console, 'error', () => {});
  const used = /"error":"(같은 이름의 책갈피[^"]*)"/.exec(engine('document_core/queries/bookmark_query.rs'))?.[1];
  assert.ok(used);
  assert.equal(describeBookmarkFailure('No bookmark.', used), t('error.bookmark.duplicate'));
  assert.equal(describeBookmarkFailure('No bookmark.', '컨트롤 인덱스 범위 초과'), 'No bookmark.');
  assert.equal(describeBookmarkFailure('No bookmark.', undefined), 'No bookmark.');
});

test('a command that fails tells its name', (context) => {
  context.mock.method(console, 'error', () => {});
  const registry = new CommandRegistry();
  const failure = new Error('렌더링 오류: 7');
  registry.register({ id: 'edit:test', label: 'Make a test', execute() { throw failure; } });
  const bus = new EventBus();
  const failures: unknown[] = [];
  bus.on('command-failed', (event) => { failures.push(event); });
  const dispatcher = new CommandDispatcher(registry, { getContext: () => ({}) } as never, bus);
  assert.equal(dispatcher.dispatch('edit:test'), false);
  assert.deepEqual(failures, [{ label: 'Make a test', error: failure }]);
});

test('no message, dialog or label shows the text of an error as it is', () => {
  const source = join(import.meta.dirname, '../src');
  const shown = /\b(showToast|alert|showError|textContent|innerHTML|innerText)\b.*(instanceof Error \?|String\((e|err|error|reason)\)|\$\{(e|err|error|reason)(\.message)?\})/;
  const found = globSync('**/*.ts', { cwd: source }).filter((file) => !file.startsWith('hwpctl')).flatMap((file) =>
    readFileSync(join(source, file), 'utf8').split('\n').filter((line) => shown.test(line)).map((line) => `${file}: ${line.trim()}`));
  assert.deepEqual(found, []);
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
