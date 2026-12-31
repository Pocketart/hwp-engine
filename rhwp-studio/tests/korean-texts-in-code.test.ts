import test from 'node:test';
import assert from 'node:assert/strict';
import { globSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { parseSync } from 'vite';

/**
 * A text for the user belongs to the language files, so that each language shows it. This test finds the Korean texts that
 * the code contains. It does not look at comments, regular expressions, messages in the console and errors for developers.
 * A `UserError` is for the user, so it counts.
 */
const EXCEPTIONS: [reason: string, files: string[]][] = [
  ['the sentence that Hancom requires', ['src/ui/credits.ts']],
  ['the name of the Korean language', ['src/i18n/languages.ts']],
  ['names of fonts', [
    'src/core/font-loader.ts', 'src/core/generated/font-rule-projections/**', 'src/core/local-fonts.ts', 'src/core/text-symbol-font.ts',
    'src/core/user-settings.ts', 'src/ui/font-set-edit-dialog.ts', 'src/ui/toolbar.ts', 'src/view/canvaskit-renderer.ts',
  ]],
  ['other names of the commands, for the search only', ['src/command/aliases.ts']],
  ['the kinds of control codes, by the names that the engine takes', ['src/core/control-code-kinds.ts']],
  ['content of a document', [
    'src/compare/diff-text.ts', 'src/core/document-counts.ts', 'src/core/hwp-constants.ts', 'src/core/numbering-defaults.ts', 'src/core/paper-defaults.ts',
    'src/core/picture-file.ts', 'src/engine/input-handler.ts', 'src/engine/input-handler-keyboard.ts',
    'src/engine/plain-text-clipboard.ts', 'src/ui/numbering-dialog.ts', 'src/ui/page-number-dialog.ts',
  ]],
  ['dialogs that get their texts with their new form', [
    'src/core/page-body-limits.ts', 'src/ui/page-border-dialog.ts', 'src/ui/page-setup-dialog.ts',
  ]],
  ['tools for developers, and the functions of the control of Hancom', [
    'src/core/rhwp-dev.ts', 'src/core/subsecond-runtime.ts', 'src/dev/**', 'src/hwpctl/**', 'src/plugin/dev-probe-plugin.ts',
  ]],
];

const studio = join(import.meta.dirname, '..');
/** A complete syllable. A single letter is the name of a key. */
const KOREAN = /[가-힣]/;
const FOR_DEVELOPERS = /^(console\.\w+|pluginError|compareDbg)$/;

type Node = { type: string; start: number; end: number } & Record<string, unknown>;

/** The Korean texts in a program, each with its line. */
export function koreanTexts(file: string, code: string): string[] {
  if (!KOREAN.test(code)) return [];
  const { program, errors } = parseSync(file, code);
  assert.deepEqual(errors, [], file);
  const source = (node: unknown) => code.slice((node as Node).start, (node as Node).end);
  const found: string[] = [];
  const visit = (node: unknown): void => {
    if (Array.isArray(node)) node.forEach(visit);
    if (!node || typeof (node as Node).type !== 'string') return;
    const { type } = node as Node;
    if (type === 'NewExpression' && /(Error|Exception)$/.test(source((node as Node).callee)) && source((node as Node).callee) !== 'UserError') return;
    if (type === 'CallExpression' && FOR_DEVELOPERS.test(source((node as Node).callee))) return;
    if ((type === 'Literal' && !(node as Node).regex) || type === 'TemplateElement') {
      const text = type === 'Literal' ? source(node) : ((node as Node).value as { raw: string }).raw.trim();
      if (KOREAN.test(text)) found.push(`${file}:${code.slice(0, (node as Node).start).split('\n').length} ${text}`);
      return;
    }
    // The constructor of an error passes on a text for developers.
    if (type === 'ClassDeclaration' && /(?<!User)Error$/.test(source((node as Node).superClass ?? { start: 0, end: 0 }))) {
      visit(withoutSuper((node as Node).body));
      return;
    }
    for (const value of Object.values(node as Node)) if (value && typeof value === 'object') visit(value);
  };
  const withoutSuper = (node: unknown): unknown => {
    if (Array.isArray(node)) return node.map(withoutSuper);
    if (!node || typeof node !== 'object') return node;
    if ((node as Node).type === 'CallExpression' && source((node as Node).callee) === 'super') return null;
    return Object.fromEntries(Object.entries(node).map(([key, value]) => [key, withoutSuper(value)]));
  };
  visit(program);
  return found;
}

const files = globSync('src/**/*.ts', { cwd: studio, exclude: ['src/i18n/locales/**'] }).sort();
const textsOf = (file: string) => koreanTexts(file, readFileSync(join(studio, file), 'utf8'));

test('the code has no Korean text for the user outside the language files', () => {
  const allowed = new Set(EXCEPTIONS.flatMap(([, patterns]) => patterns.flatMap((pattern) => globSync(pattern, { cwd: studio }))));
  assert.deepEqual(files.filter((file) => !allowed.has(file)).flatMap(textsOf), [], 'Move the text to ko.ts and en.ts, and show it with t()');
});

test('each exception still has a Korean text', () => {
  const unused = EXCEPTIONS.flatMap(([, patterns]) => patterns)
    .filter((pattern) => !globSync(pattern, { cwd: studio }).some((file) => file.endsWith('.ts') && textsOf(file).length));
  assert.deepEqual(unused, []);
});

test('the search finds a text for the user and passes over a text for developers', () => {
  const code = `
    // 주석
    const label = '확인'; const key = 'ㄴ'; const line = \`\${1}쪽\`; throw new UserError('암호');
    class StopError extends Error { constructor() { super('멈춤'); this.label = '제목'; } }
    console.warn('경고'); throw new Error('오류'); /표 크기/.test(label);`;
  assert.deepEqual(koreanTexts('a.ts', code).map((text) => text.replace(/^\S+ /, '')), ["'확인'", '쪽', "'암호'", "'제목'"]);
});
