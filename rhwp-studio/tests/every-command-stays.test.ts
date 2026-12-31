/**
 * No command of the old page is lost, and each one is in a menu.
 *
 * The toolbar can change its tools. The menus have all of them, with the names and the keys of Hancom's program.
 */
import test from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const root = dirname(dirname(fileURLToPath(import.meta.url)));
const html = readFileSync(join(root, 'index.html'), 'utf8');
const menus = html.slice(html.indexOf('<nav id="menu-bar"'), html.indexOf('</nav>'));
const commandsOf = (markup: string) => new Set(Array.from(markup.matchAll(/data-cmd="([^"]+)"/g), (match) => match[1]));

/** All commands of the page before the new interface: its menus and both rows of tools. */
const OLD_PAGE: Record<string, string> = {
  edit: `
    compare-documents copy cut delete document-history find find-again find-replace format-copy format-paste
    goto paste redo select-all undo`,
  file: `
    about export-doc export-html new-doc open page-setup print print-to-pdf save save-as save-as-hwp
    save-as-hwpx`,
  format: `
    align-center align-distribute align-justify align-left align-right bold bullet-shape char-shape
    font-size-decrease font-size-increase italic level-decrease level-increase line-spacing-decrease
    line-spacing-increase object-properties para-num-shape para-shape style-dialog toggle-numbering underline`,
  insert: `
    bookmark caption-bottom caption-lb caption-lm caption-lt caption-none caption-rb caption-rm caption-rt
    caption-top comment endnote endnote-shape equation field flip-horz flip-vert footnote hyperlink image
    memo-here note-close para-band picture-crop picture-crop-reset picture-delete picture-props rotate-ccw
    rotate-cw shape symbols textbox`,
  page: `
    apply-hf-template break col-1 col-2 col-3 col-left col-right col-settings column-break footer-create
    header-create headerfooter-close headerfooter-delete headerfooter-next headerfooter-prev hide-current
    insert-field-filename insert-field-pagenum insert-field-totalpage new-page-num page-border section-settings
    setup`,
  table: `
    block-avg block-formula block-product block-sum border-each border-one cell-height-equal cell-merge
    cell-props cell-split cell-width-equal create decimal-add decimal-remove delete-row-col insert-row-col
    thousand-sep transpose-copy transpose-paste`,
  tool: `
    options`,
  view: `
    border-transparent ctrl-mark grid-settings memo-guides memo-list memo-visibility para-mark skin-default
    skin-flat skin-oldschool theme-dark theme-light theme-system toggle-clip toggle-grid toolbox-basic
    toolbox-format zoom-100 zoom-125 zoom-150 zoom-200 zoom-300 zoom-50 zoom-500 zoom-75 zoom-dialog
    zoom-fit-page zoom-fit-width zoom-in zoom-out`,
};
/**
 * These two gave equal columns in place of a narrow and a wide one, because the engine has no width for each column.
 * They stay away until it has one.
 */
const WRONG = ['page:col-left', 'page:col-right'];
/** One command of the menus does the work of these: the dialog has the 66 old entries for headers and footers. */
const REPLACED: Record<string, string> = {
  'page:apply-hf-template': 'page:header-footer',
  'insert:picture-props': 'format:object-properties',
  'insert:endnote-shape': 'insert:footnote-shape',
  'page:hide-current': 'page:hide',
  // One entry puts the comma in, another one takes it away.
  'table:thousand-sep': 'table:separator-add',
};
/** The old row of formats had these without a command. */
const OLD_FORMATS = 'bold italic underline strikethrough emboss engrave outline superscript subscript align-split toggle-bullet';

test('each command of the old page is in a menu', () => {
  const now = commandsOf(menus);
  const old = [
    ...Object.entries(OLD_PAGE).flatMap(([group, names]) => names.trim().split(/\s+/).map((name) => `${group}:${name}`)),
    ...OLD_FORMATS.split(' ').map((name) => `format:${name}`),
  ];
  assert.equal(new Set(old).size, 153 + 8 /* bold, italic and underline are in both */, 'the list of the old page is complete');
  assert.deepEqual(old.filter((id) => !now.has(REPLACED[id] ?? id) && !WRONG.includes(id)), []);
});

test('each command of the page exists', () => {
  const folder = join(root, 'src/command/commands');
  const files = [...readdirSync(folder).map((file) => join(folder, file)), join(root, 'src/view/window-parts.ts')];
  const source = files.map((file) => readFileSync(file, 'utf8')).join('\n');
  const missing = [...commandsOf(html)].filter((id) => {
    const [group, name] = id.split(':');
    // view.ts and table.ts make some commands from a prefix, for example view:zoom-125
    return !source.includes(`'${id}'`) && !source.includes(`\`${group}:${name.split('-')[0]}-`);
  });
  assert.deepEqual(missing, []);
});

test('each text of the page is in both languages, and the Korean one is the text of the page', async () => {
  const ko = (await import('../src/i18n/locales/ko.ts')).default as Record<string, string>;
  const en = (await import('../src/i18n/locales/en.ts')).default as Record<string, string>;
  const keys = Array.from(html.matchAll(/data-i18n(?:-[a-z-]+)?="([^"]+)"/g), (match) => match[1]);
  assert.deepEqual(keys.filter((key) => !ko[key] || !en[key]), []);
  assert.deepEqual([...new Set(keys)].filter((key) => /[가-힣]/.test(en[key]) && !/font|sample|Size|Lang/.test(key)), []);
  const plain = Array.from(html.matchAll(/data-i18n="([^"]+)">([^<]+)</g), ([, key, text]) => ({ key, text: text.trim() }));
  const decoded = (text: string) => text.replace(/&amp;/g, '&').replace(/&lt;/g, '<').replace(/&gt;/g, '>');
  assert.deepEqual(plain.filter(({ key, text }) => text && decoded(text) !== ko[key].trim()), []);
});

test('the menus have the order and the names of Hancom, and each command is in one place', () => {
  const titles = Array.from(menus.matchAll(/class="menu-title"[^>]*>([^<]+)</g), (match) => match[1]);
  assert.deepEqual(titles, ['파일', '편집', '보기', '입력', '서식', '쪽', '보안', '도구', '표', '도움말']);
  const found = Array.from(menus.matchAll(/data-cmd="([^"]+)"/g), (match) => match[1]);
  assert.deepEqual(found.filter((id, index) => found.indexOf(id) !== index), []);
});
