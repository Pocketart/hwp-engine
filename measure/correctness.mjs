#!/usr/bin/env node
// Counts what an engine loses in all documents of `samples`: after the opening, after edits, and after a save.
//
//   cargo build --profile release-test --example correctness
//   node measure/correctness.mjs --engine rocket-hwp=target/release-test/examples/correctness --save
//
// `--jobs N` sets the number of processes, `--only TEXT` takes the documents with this text in their name, and `--kind simple,undo`
// does only these edits. `hancom` compares the pages with PDFs and page counts of Hancom's program.
//
// `--save` writes the values of each document to measure/results/correctness-NAME.tsv, and the sums to correctness.json. rhwp does
// not change, so its values stay, and nobody measures it again. `--commit SHA` names another version than that of this folder.
// A file of output/correctness in the place of the program saves an earlier run: `--engine rocket-hwp=output/correctness/rocket-hwp.jsonl`.
//
// Each document has a process of its own. A document that stops the engine, or that needs more than 120 seconds of processor
// time, counts separately.
import { execFileSync, spawn } from 'node:child_process'
import { createHash } from 'node:crypto'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { ROOT } from './browser.mjs'

const SECONDS = 120
const KINDS = ['types', 'simple', 'amounts', 'undo', 'hancom']
const OUT = path.join(ROOT, 'output/correctness')

const given = (name, other) => (process.argv.includes(name) ? process.argv[process.argv.indexOf(name) + 1] : other)
const engines = process.argv.flatMap((one, at) => (one === '--engine' ? [process.argv[at + 1].split('=')] : []))
const jobs = Number(given('--jobs', os.availableParallelism()))
const only = given('--only', '')
const kinds = given('--kind', KINDS.join()).split(',')

const lines = (file) => fs.readFileSync(path.join(ROOT, file), 'utf8').split('\n').filter((line) => line && !line.startsWith('#')).map((line) => line.split('\t'))

/** All documents, the largest first, so that no long one starts at the end. */
function documents(kind) {
  let found = []
  const look = (folder) => {
    for (const one of fs.readdirSync(path.join(ROOT, folder), { withFileTypes: true })) {
      const name = `${folder}/${one.name}`
      if (one.isDirectory()) look(name)
      else if (/\.hwpx?$/.test(one.name) && name.includes(only)) found.push([fs.statSync(path.join(ROOT, name)).size, name])
    }
  }
  look('samples')
  if (kind === 'hancom') {
    const known = new Set([...lines('tests/fixtures/oracle_page_count_baseline.tsv'), ...lines('tests/fixtures/hancom_mac/pages.tsv')].map(([name]) => name))
    found = found.filter(([, name]) => known.has(name) || /^samples\/(public|stress|functions)\//.test(name))
    look('tests/fixtures/hancom_mac')
    look('tests/fixtures/edited')
    found = found.filter(([, name]) => !name.includes('.hancom.'))
  }
  return found.sort((a, b) => b[0] - a[0] || (a[1] < b[1] ? -1 : 1)).map(([, name]) => name)
}

/** Runs one document. Gives its steps, and how it ended if it did not come to the end. */
const run = (program, kind, name) => new Promise((done) => {
  const child = spawn('/bin/sh', ['-c', `ulimit -t ${SECONDS}; exec "$0" "$@"`, program, kind, name], { cwd: ROOT, stdio: ['ignore', 'pipe', 'pipe'] })
  let [text, last] = ['', '']
  child.stdout.on('data', (data) => { text += data })
  child.stderr.on('data', (data) => { last = (last + data).slice(-2000) })
  child.on('close', (code, signal) => {
    const steps = Object.fromEntries(text.split('\n').filter((line) => line.endsWith('}')).map((line) => JSON.parse(line)).map(({ step, ...rest }) => [step, rest]))
    const stop = code === 0 ? undefined : ['SIGXCPU', 'SIGKILL'].includes(signal) || [137, 152].includes(code) ? 'too long' : 'stopped'
    done({ name, kind, ...steps, ...(stop && { stop, why: last.match(/panicked at [^]*?(?=\n(note|LAYOUT)|$)/)?.[0] ?? signal ?? code }) })
  })
})

/** The values of a document without its zeros. Two engines with the same `edits` made the same edits at the same places. */
function short({ stop, refused, opened, edited, amounts, hwpx, hwp, commands, undone, lines, characters, saved, letter }) {
  const some = (values) => {
    const list = Object.entries(values).map(([key, value]) => [key, value && typeof value === 'object' && !Array.isArray(value) ? some(value) : value])
    const left = list.filter(([, value]) => (Array.isArray(value) ? value.length : value))
    return left.length ? Object.fromEntries(left) : undefined
  }
  const pick = (step, ...names) => Object.fromEntries(names.map((name) => [name, step[name]]))
  const faults = (step) => step && some({ ...step.hidden, lost: step.lost, ...pick(step, 'in another cell', 'other pages', 'other parts', 'parts at another place', 'cells', 'on a page'), 'no file': Boolean(step['no file'] ?? step.stopped) })
  const all = {
    stop: stop ?? (refused && 'refused'), pages: opened?.pages, alone: opened?.['several on a sheet'] ? false : undefined,
    edits: edited && createHash('sha256').update(edited.what).digest('hex').slice(0, 8),
    has: edited && some(edited.has), opened: opened?.hidden && faults(opened), edited: faults(edited), hwpx: faults(hwpx), hwp: faults(hwp),
    amounts: amounts && some(pick(amounts, 'cells', 'on a page')), commands: commands && some({ made: commands.made, wrong: commands.wrong.length }),
    undone: undone && { edits: undone.what.length, ...some({ 'other pages': undone['other pages'], 'other parts': undone['other parts'] }) },
    lines: lines && [lines.all, lines.wrong], characters: characters && [characters.all, characters['on no page'], characters['on another page']], saved: saved && [saved.hwp, saved.hwpx], letter: letter?.pages,
  }
  return Object.fromEntries(Object.entries(all).filter(([, value]) => value !== undefined))
}

const fileOf = (engine) => path.join(ROOT, `measure/results/correctness-${engine}.tsv`)
const SUMS = path.join(ROOT, 'measure/results/correctness.json')

const git = (...words) => execFileSync('git', words, { cwd: ROOT, encoding: 'utf8', maxBuffer: 1 << 26 })

function save(engine, rows) {
  const file = fileOf(engine)
  const before = fs.existsSync(file) ? fs.readFileSync(file, 'utf8').split('\n').filter(Boolean) : []
  const values = new Map(before.map((line) => [line.split('\t').slice(0, 2).join('\t'), line.split('\t')[2]]))
  // A full run takes the documents out that are not there any more.
  const done = new Set(rows.map((row) => row.kind))
  if (!only) for (const key of values.keys()) if (done.has(key.split('\t')[0])) values.delete(key)
  const commit = given('--commit') ?? git('rev-parse', '--short=9', 'HEAD').trim()
  // rhwp was not repaired for the documents that came to `samples` later, so the sums also have a part without them.
  const own = new Set(git('ls-tree', '-rz', '--name-only', commit, 'samples', 'tests/fixtures/edited').split('\0').map((name) => name.normalize('NFC')))
  for (const row of rows) {
    const found = short(row)
    if (!Object.keys(found).length) continue
    values.set(`${row.kind}\t${row.name}`, JSON.stringify({ ...found, ...(own.has(row.name.normalize('NFC')) ? {} : { new: true }) }))
  }
  fs.writeFileSync(file, [...values].map((one) => one.join('\t')).sort().map((line) => `${line}\n`).join(''))
  const saved = fs.existsSync(SUMS) ? JSON.parse(fs.readFileSync(SUMS, 'utf8')) : { engines: {} }
  saved.engines[engine] = { commit, date: new Date().toLocaleDateString('sv') }
  const { engines } = saved
  const text = JSON.stringify({ engines, seconds: SECONDS, ...sums(Object.keys(engines)) }, null, 1)
  fs.writeFileSync(SUMS, `${text.replace(/\[[\d\s,]+\]/g, (list) => JSON.stringify(JSON.parse(list)).replaceAll(',', ', '))}\n`)
}

/** The sums of each engine, for the documents that all engines finished with the same edits. */
export function sums(names) {
  const all = names.map((name) => new Map(fs.readFileSync(fileOf(name), 'utf8').split('\n').filter(Boolean).map((line) => line.split('\t')).map(([kind, name, text]) => [`${kind}\t${name}`, JSON.parse(text)])))
  const of = (kind) => [...all[0].keys()].filter((key) => key.startsWith(`${kind}\t`) && all.every((one) => one.has(key))).map((key) => [key.split('\t')[1], all.map((one) => one.get(key))])
  const result = {}
  for (const kind of ['types', 'simple']) {
    const rows = of(kind)
    const same = rows.filter(([, values]) => values.every((one) => one.edits && !one.stop && one.edits === values[0].edits))
    const old = same.filter(([, values]) => values.every((one) => !one.new))
    const count = (find, list = same) => names.map((_, e) => list.reduce((sum, [, values]) => sum + (Number(find(values[e])) || 0), 0))
    const objects = (one) => Object.values(one ?? {}).reduce((sum, value) => sum + value, 0)
    const step = (key, list) => ({
      letters: count((x) => x[key]?.letters, list), numbers: count((x) => x[key]?.numbers, list), objects: count((x) => objects(x[key]?.objects), list),
      formats: count((x) => x[key]?.formats, list), documents: count((x) => Boolean(x[key]?.letters || x[key]?.formats || x[key]?.objects), list),
    })
    const after = (key) => ({ ...step(key), 'lost letters': count((x) => x[key]?.lost?.letters), 'lost numbers': count((x) => x[key]?.lost?.numbers), 'lost objects': count((x) => objects(x[key]?.lost?.objects)),
      'other pages': count((x) => x[key]?.['other pages']), 'documents with other pages': count((x) => x[key]?.['other pages'] > 0),
      'in another cell': count((x) => x[key]?.['in another cell']), 'parts at another place': count((x) => x[key]?.['parts at another place']),
      'other parts': count((x) => x[key]?.['other parts']), 'documents with other parts': count((x) => x[key]?.['other parts'] > 0), 'no file': count((x) => x[key]?.['no file']) })
    const has = (find) => same.reduce((sum, [, values]) => sum + (find(values[0].has ?? {}) || 0), 0)
    result[kind] = {
      documents: rows.length, same: same.length, pages: same.reduce((sum, [, values]) => sum + values[0].pages, 0),
      stopped: names.map((_, e) => rows.filter(([, values]) => values[e].stop === 'stopped').length),
      'too long': names.map((_, e) => rows.filter(([, values]) => values[e].stop === 'too long').length),
      refused: names.map((_, e) => rows.filter(([, values]) => values[e].stop === 'refused').length),
      has: { letters: has((x) => x.letters), numbers: has((x) => x.numbers), objects: has((x) => objects(x.objects)) },
      opened: step('opened'), edited: step('edited'), hwpx: after('hwpx'), hwp: after('hwp'),
      'samples of rhwp': { documents: old.length, opened: step('opened', old), edited: step('edited', old) },
    }
  }
  const cells = of('amounts').filter(([, values]) => values.every((one) => one.amounts && !one.stop && one.amounts.cells === values[0].amounts.cells))
  const wrongCells = (find) => names.map((_, e) => cells.reduce((sum, [, values]) => sum + (Number(find(values[e])) || 0), 0))
  result.amounts = {
    documents: cells.length, cells: cells.reduce((sum, [, values]) => sum + values[0].amounts.cells, 0), 'on a page': wrongCells((x) => x.amounts['on a page']),
    hwpx: wrongCells((x) => x.hwpx?.cells), hwp: wrongCells((x) => x.hwp?.cells), 'on a page after hwpx': wrongCells((x) => x.hwpx?.['on a page']), 'on a page after hwp': wrongCells((x) => x.hwp?.['on a page']),
    'no file': wrongCells((x) => Number(x.hwpx?.['no file'] ?? 0) + Number(x.hwp?.['no file'] ?? 0)), commands: wrongCells((x) => x.commands?.made), 'wrong commands': wrongCells((x) => x.commands?.wrong),
  }
  const undone = of('undo').filter(([, values]) => values.every((one) => one.undone && !one.stop && one.undone.edits === values[0].undone.edits))
  const wrong = (key) => names.map((_, e) => undone.reduce((sum, [, values]) => sum + (values[e].undone[key]?.length ?? 0), 0))
  result.undo = { documents: undone.length, edits: undone.reduce((sum, [, values]) => sum + values[0].undone.edits, 0), 'other pages': wrong('other pages'), 'other parts': wrong('other parts') }
  result.hancom = hancom(new Map(of('hancom')), names.length)
  return result
}

const OLD = 'samples with a PDF'
/** The page counts of Hancom's program, and the lines of its PDFs that are on another page of the engine. */
function hancom(rows, engines) {
  const each = [...Array(engines).keys()]
  const groups = {}
  const add = (group, name, pages, find = (one) => one.pages) => {
    const values = rows.get(name)
    // Some of these old PDFs have several pages on a sheet.
    if (!values || (group === OLD && values.some((one) => one.alone === false))) return
    groups[group] ??= { documents: 0, correct: each.map(() => 0) }
    groups[group].documents++
    for (const e of each) if (pages.includes(find(values[e]))) groups[group].correct[e]++
  }
  for (const [name, pages] of lines('tests/fixtures/oracle_page_count_baseline.tsv')) add(OLD, name, pages.split(',').map(Number))
  for (const [name, pages, after] of lines('tests/fixtures/hancom_mac/pages.tsv').slice(1)) {
    add('HWP for Mac', name, [Number(pages)])
    if (Number(after)) add('HWP for Mac, after one letter', name, [Number(after)], (one) => one.letter)
  }
  for (const group of ['public', 'stress', 'functions']) {
    for (const [name, pages] of lines(`tests/fixtures/${group}/results.tsv`).slice(1)) {
      const file = `samples/${group}/${name}`
      add(group, file, [Number(pages)])
      for (const [at, format] of ['HWP', 'HWPX'].entries()) add(`${group}, after a save as ${format}`, file, [Number(pages)], (one) => one.saved?.[at])
      const values = rows.get(file)
      if (!values?.every((one) => one.lines)) continue
      groups[group].lines = (groups[group].lines ?? 0) + values[0].lines[0]
      groups[group]['wrong lines'] = (groups[group]['wrong lines'] ?? each.map(() => 0)).map((sum, e) => sum + values[e].lines[1])
    }
  }
  for (const [name, pages] of lines('tests/fixtures/edited/results.tsv').slice(1)) {
    const file = `tests/fixtures/edited/${name}`
    add('edited', file, [Number(pages)])
    const values = rows.get(file)
    if (!values?.every((one) => one.characters)) continue
    groups.edited.characters = (groups.edited.characters ?? 0) + values[0].characters[0]
    for (const [at, key] of ['on no page', 'on another page'].entries()) {
      groups.edited[key] = (groups.edited[key] ?? each.map(() => 0)).map((sum, e) => sum + values[e].characters[at + 1])
    }
  }
  return groups
}

const list = kinds.flatMap((kind) => documents(kind).map((name) => [kind, name]))
fs.mkdirSync(OUT, { recursive: true })
for (const [engine, program] of engines) {
  if (program.endsWith('.jsonl')) {
    save(engine, fs.readFileSync(program, 'utf8').split('\n').filter(Boolean).map((line) => JSON.parse(line)))
    continue
  }
  const start = Date.now()
  const out = fs.createWriteStream(path.join(OUT, `${engine}${only || kinds.length < KINDS.length ? `-${kinds.join('-')}` : ''}.jsonl`))
  const rows = []
  let next = 0
  await Promise.all(Array.from({ length: jobs }, async () => {
    while (next < list.length) {
      const [kind, name] = list[next++]
      rows.push(await run(path.resolve(program), kind, name))
      out.write(`${JSON.stringify(rows.at(-1))}\n`)
      if (rows.length % 500 === 0) console.log(`${engine}: ${rows.length} of ${list.length}, ${Math.round((Date.now() - start) / 1000)} s`)
    }
  }))
  await new Promise((done) => { out.end(done) })
  console.log(`${engine}: ${list.length} runs in ${Math.round((Date.now() - start) / 1000)} s`)
  if (process.argv.includes('--save')) save(engine, rows)
}
