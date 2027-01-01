#!/usr/bin/env node
// Writes the tables of functions in docs/FEATURES.md and README.md from docs/features.tsv. Never change such a table by hand.
//
//   node scripts/features.mjs            # writes the tables
//   node scripts/features.mjs --check    # stops with an error if a table does not show the data
//
// A table or a sentence stands between the lines `<!-- features NAME -->` and `<!-- end -->`. The names are the keys of `tables` below.
// A state of rhwp with a question mark means that we were not sure. The tables show an asterisk for it.
import fs from 'node:fs'

const file = (name) => new URL(`../${name}`, import.meta.url)
/** The states, from the best to the worst. */
const STATES = { yes: 'Yes', partly: 'Partly', engine: 'Engine', no: 'No', '-': '–' }
const ORDER = Object.keys(STATES)

const [head, ...lines] = fs.readFileSync(file('docs/features.tsv'), 'utf8').replace(/\n$/, '').split('\n').map((line) => line.split('\t'))
const rows = lines.map((cells, i) => {
  const row = Object.fromEntries(head.map((name, at) => [name, cells[at]]))
  row.sure = !row.rhwp?.endsWith('?')
  row.rhwp = row.rhwp?.replace('?', '')
  // An empty cell means that the development branch of rhwp has the same state as its last version.
  row['rhwp devel'] ||= row.rhwp
  const wrong = ['rhwp', 'rhwp devel', 'rocket-hwp'].find((name) => !ORDER.includes(row[name]))
  if (wrong || cells.length !== head.length) throw new Error(`docs/features.tsv, line ${i + 2}: ${wrong ? `no such state in "${wrong}"` : 'wrong number of cells'}`)
  return row
})

const table = (align, top, body) => [top, align, ...body].map((cells) => `| ${cells.join(' | ')} |`).join('\n')
const count = (list, program, state) => list.filter((row) => row[program] === state).length
/** Two texts, the better one in bold. */
const mark = (texts, order) => texts.map((text, i) => (order[i] > order[1 - i] ? `**${text}**` : text))
const states = (row, program) => {
  const pair = [STATES[row[program]] + (row.sure ? '' : '\\*'), STATES[row['rocket-hwp']]]
  return mark(pair, [row[program], row['rocket-hwp']].map((state) => -ORDER.indexOf(state)))
}
const groups = [...new Set(rows.map((row) => row.group))].map((name) => [name, rows.filter((row) => row.group === name)])
const quote = (text) => `\`${text}\``
const RIGHT = '---:'

const yes = (list) => ['rhwp', 'rocket-hwp'].map((program) => count(list, program, 'yes'))

const tables = {
  total: `Of the ${rows.length} functions of HWP for Mac that we examined, **${yes(rows)[1]}** work fully in this editor, and ${yes(rows)[0]} in the editor of rhwp:`,
  summary: table(['---', RIGHT, RIGHT, RIGHT], ['Group', 'Functions', 'rhwp', 'rocket-hwp'],
    [...groups, ['**All**', rows]].map(([name, list]) => [name, list.length, ...mark(yes(list), yes(list))])),
  groups: table(['---', RIGHT, RIGHT, RIGHT, RIGHT, RIGHT], ['Group', 'Functions', 'rhwp: yes', 'rocket-hwp: yes', 'rhwp: partly', 'rocket-hwp: partly'],
    [...groups, ['**All**', rows]].map(([name, list]) => [name, list.length, ...mark(yes(list), yes(list)), count(list, 'rhwp', 'partly'), count(list, 'rocket-hwp', 'partly')])),
  states: table(['---', RIGHT, RIGHT, RIGHT], ['State', 'rhwp', 'rhwp, branch `devel`', 'rocket-hwp'],
    ORDER.map((state) => [STATES[state], ...['rhwp', 'rhwp devel', 'rocket-hwp'].map((program) => count(rows, program, state))])),
  devel: table(['---', '---', '---', '---'], ['Function', 'rhwp', 'rhwp, branch `devel`', 'rocket-hwp'],
    rows.filter((row) => row['rhwp devel'] !== row.rhwp).map((row) => [row.function, STATES[row.rhwp], ...states(row, 'rhwp devel')])),
  rows: groups.map(([name, list]) => `### ${name}\n\n${table(['---', '---', '---', '---', '---'], ['Function', 'Korean name', 'rhwp', 'rocket-hwp', 'Note'],
    list.map((row) => [row.function, quote(row.korean), ...states(row, 'rhwp'), row.note]))}`).join('\n\n'),
}

for (const name of ['README.md', 'docs/FEATURES.md']) {
  const before = fs.readFileSync(file(name), 'utf8')
  const after = before.replace(/(<!-- features (\w+) -->\n)[^]*?(<!-- end -->)/g, (_, start, key, end) => {
    if (!tables[key]) throw new Error(`${name}: there is no table ${key}`)
    return `${start}${tables[key]}\n${end}`
  })
  if (before === after) continue
  if (process.argv.includes('--check')) {
    console.error(`${name} does not show docs/features.tsv. Run node scripts/features.mjs`)
    process.exitCode = 1
  } else fs.writeFileSync(file(name), after)
}
