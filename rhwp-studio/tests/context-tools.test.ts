/** Which tools the toolbar shows at a place, and that each table tool also is in a menu or is a step of the editor. */
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { toolContext } from '../src/ui/context-tools.ts';

const read = (path: string) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');
const none = { note: false, headerFooter: false, picture: false, table: false };

test('a mode goes first, then a selected picture, then the table', () => {
  assert.equal(toolContext(none), null);
  assert.equal(toolContext({ ...none, table: true }), 'table');
  assert.equal(toolContext({ ...none, table: true, picture: true }), 'rotate');
  assert.equal(toolContext({ ...none, table: true, picture: true, headerFooter: true }), 'headerfooter');
  assert.equal(toolContext({ note: true, headerFooter: true, picture: true, table: true }), 'note');
});

test('the table tools are commands of the editor, and the menu "Table" keeps all of its own', () => {
  const html = read('index.html');
  const start = html.indexOf('tb-table-group');
  const tools = html.slice(start, html.indexOf('id="tb-more"', start));
  const registry = read('src/command/commands/table.ts');
  const commands = [...tools.matchAll(/data-cmd="([^"]+)"/g)].map((match) => match[1]);
  assert.equal(new Set(commands).size, 10);
  for (const command of commands) {
    assert.ok(registry.includes(`id: '${command}'`), `${command} is a command`);
    const definition = registry.slice(registry.indexOf(`id: '${command}'`));
    assert.doesNotMatch(definition.slice(0, definition.indexOf('\n  },')), /execute\(\) \{\}/, `${command} does something`);
  }
  for (const command of ['cell-props', 'border-each', 'border-one', 'insert-row-col', 'delete-row-col', 'cell-split', 'cell-merge', 'cell-height-equal', 'cell-width-equal']) {
    assert.match(html, new RegExp(`class="md-item[^"]*" data-cmd="table:${command}"`), `${command} is in the menu`);
  }
});

test('the status bar and the rulers use the tokens of the theme', () => {
  const status = read('src/styles/status-bar.css');
  assert.match(status, /\.stb-message \{[^}]*color: var\(--color-text-muted\)/, 'a message is quiet');
  assert.doesNotMatch(status, /--doc-paper/, 'no white line in the dark theme');
  assert.match(read('src/view/ruler.ts'), /outside: cssVar\('--doc-workspace'/);
});
