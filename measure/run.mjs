#!/usr/bin/env node
// Measures the speed of the engine. All times are medians in ms.
//
//   (cd rhwp-studio && npm ci)                        # once, for puppeteer-core
//   node measure/run.mjs pkg --quick                  # one round with the longest document, and no checks
//   node measure/run.mjs before=OLD/pkg pkg --quick   # two builds: only what changed
//   node measure/run.mjs pkg --save                   # everything, then the saved results, the tables and the charts
//
//   --case speed,batch     only these files of measure/cases. Each one says what it measures
//   --only waste,15_       only the documents with this name, or with this text in the name of the file
//   --public | --stress    the documents of samples/public or of samples/stress
//   --rounds N             3 if you do not say it
//
// `--case work` is what a person does with the editor. It needs the finished editor too: `npm run build` in rhwp-studio.
//
// The times of rhwp and of HWP for Mac are saved in measure/results, because those programs do not change. So nobody measures
// them again. For a new case, measure rhwp one time with `rhwp=OLD/pkg --case NAME --save`.
//
// The builds take turns: each round uses a new instance of each build, and the next round begins with the other one. Stop other
// work on the computer first. CHROME is the program of Chromium or Chrome, if it is not in a usual place.
import { execFileSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { ROOT, programIn, startBrowser } from './browser.mjs'
import * as batch from './cases/batch.mjs'
import * as formats from './cases/formats.mjs'
import * as program from './cases/program.mjs'
import * as speed from './cases/speed.mjs'
import * as work from './cases/work.mjs'
import { median, now, time } from './engine.mjs'
import { middle, read, show, tablesOf } from './report.mjs'

const CASES = { speed, program, formats, batch, work }
const FORK = 'rocket-hwp'
const args = process.argv.slice(2)
const flag = (name) => args.includes(name) && Boolean(args.splice(args.indexOf(name), 1))
const option = (name) => (args.includes(name) ? args.splice(args.indexOf(name), 2)[1] : undefined)
const quick = flag('--quick')
const save = flag('--save')
const group = ['public', 'stress'].find((name) => flag(`--${name}`))
const only = (option('--only') ?? (quick && !group ? 'waste' : undefined))?.split(',')
const names = option('--case')?.split(',') ?? Object.keys(CASES).filter((name) => !CASES[name].named && (!group || name !== 'program'))
const needed = Math.max(...names.map((name) => CASES[name]?.rounds ?? 3))
const rounds = Number(option('--rounds') ?? (quick ? 1 : needed))
const packages = args.map((one) => (one.includes('=') ? one.split('=') : [FORK, one])).map(([name, folder]) => ({ name, folder: path.resolve(folder) }))
const wrong = !packages.length ? 'Name a package.'
  : names.find((name) => !CASES[name]) ? `The cases are ${Object.keys(CASES).join(', ')}.`
    : packages.find(({ folder }) => !fs.existsSync(path.join(folder, 'rhwp_bg.wasm'))) ? 'A package is a folder with rhwp_bg.wasm.'
      : save && names.includes('work') && work.lanes(quick) > 1 ? 'Saved times of `work` come from one browser. Do not set WORK_LANES.'
      : save && (only || group || rounds < needed) ? `Saved results have all documents and ${needed} rounds or more.` : undefined
if (wrong) {
  console.error(`${wrong}\nnode measure/run.mjs [NAME=]PACKAGE ... [--quick] [--save] [--case NAMES] [--only NAMES] [--public | --stress] [--rounds N]`)
  process.exit(2)
}

/** The time of fixed work. It shows if the computer is as fast as it was for the saved times. */
const pace = () => median(Array.from({ length: 9 }, () => time(() => {
  const numbers = new Float64Array(1 << 16)
  for (let i = 0, x = 1; i < 5e6; i++) {
    x = (Math.imul(x, 1103515245) + 12345) >>> 0
    numbers[x >>> 16] += Math.sqrt(x)
  }
})))
const documentsOf = (name) => {
  const folder = `samples/${group}`
  const all = !group ? CASES[name].documents : fs.readdirSync(path.join(ROOT, folder)).filter((file) => /\.hwpx?$/.test(file)).sort()
    .map((file) => ({ name: file, title: file, file: `${folder}/${file}` }))
  return all.filter((one) => !only || only.some((text) => one.name === text || path.basename(one.file).includes(text)))
}

const computer = { processor: os.cpus()[0].model, memory: `${Math.round(os.totalmem() / 2 ** 30)} GB`, date: new Date().toISOString().slice(0, 10), pace: pace() }
const bytesOf = (file) => new Uint8Array(fs.readFileSync(path.join(ROOT, file)))
const image = bytesOf(batch.picture)
const begin = now()
const seconds = {}
const measured = {}
let browser
for (const name of names) {
  const from = now()
  const { round, where } = CASES[name]
  const saved = read(`${name}.json`)
  const documents = documentsOf(name)
  if (!documents.length) continue
  if (where === 'browser') browser ??= await startBrowser()
  if (name === 'speed') for (const one of documents) {
    one.spots = saved?.documents.find(({ file }) => file === one.file)?.spots ?? await speed.find({ ...programIn(packages[0].folder), bytes: bytesOf(one.file) })
  }
  const results = documents.map(() => packages.map(() => []))
  for (let turn = 0; turn < rounds; turn++) {
    console.error(`${name}, round ${turn + 1} of ${rounds}`)
    for (const [d, one] of documents.entries()) {
      const order = [...packages.keys()]
      if (turn % 2) order.reverse()
      for (const p of order) {
        const more = { spots: one.spots, page: one.page, quick, checks: turn === 0 && !quick }
        const { folder } = packages[p]
        results[d][p].push(await (where === 'editor' ? round({ folder, quick, turn, packages: packages.map((one) => one.folder) }) : where === 'browser' ? browser.run(name, folder, one.file, more)
          : round({ ...programIn(folder), bytes: bytesOf(one.file), image, ...more })))
      }
    }
  }
  measured[name] = { documents, packages: packages.map((one) => ({ name: one.name, ...computer })), results }
  seconds[name] = Math.round((now() - from) / 1000)
}
await browser?.close()

/** The new results beside the saved ones of the programs that were not measured now. */
function withSaved(name, data) {
  const saved = read(`${name}.json`)
  const at = data.documents.map(({ file }) => saved?.documents.findIndex((one) => one.file === file) ?? -1)
  if (at.includes(-1)) return data
  const kept = [...saved.packages.keys()].filter((p) => !data.packages.some((one) => one.name === saved.packages[p].name))
  return { ...data, packages: [...kept.map((p) => saved.packages[p]), ...data.packages],
    results: data.results.map((now, d) => [...kept.map((p) => saved.results[at[d]][p]), ...now]) }
}
const shown = Object.fromEntries(Object.entries(measured).map(([name, data]) => [name, packages.length > 1 ? data : withSaved(name, data)]))
if (packages.length === 1) for (const [name, table] of Object.entries(tablesOf(shown))) console.log(`\n${name}\n${table}`)
else {
  // One round can differ by more than 10 % without a reason.
  const noise = rounds < 3 ? 0.2 : 0.1
  const changed = Object.entries(measured).flatMap(([name, { documents, results }]) => documents.flatMap((one, d) => {
    const [before, after] = results[d].map((all) => all.map((round) => new Map(CASES[name].values(round))))
    return [...before[0].keys()].flatMap((what) => {
      const [a, b] = [before, after].map((all) => middle(all.map((round) => round.get(what))))
      // Less than 0.1 ms is noise.
      return Math.abs(a - b) > 0.1 && Math.max(a / b, b / a) > 1 + noise ? [[b / a, `${one.title}, ${what}: ${show(a)} → ${show(b)} ms`]] : []
    })
  })).sort(([a], [b]) => b - a)
  console.log(`\nChanged by more than ${100 * noise} %, the slower ones first:\n${changed.map(([times, text]) => `${times > 1 ? 'slower' : 'faster'}  ${text}`).join('\n') || 'nothing'}`)
  // The checks of the batches: what fails in one of the builds only, or in another way.
  const failed = (tablesOf({ batch: measured.batch })['batch-failed'] ?? '').split('\n').slice(2).filter((row) => { const [, , a, b] = row.split('|'); return a !== b })
  for (const [p, of] of (measured.work?.results[0] ?? []).entries()) for (const text of work.problems(of[0])) failed.push(`${packages[p].name}: ${text}`)
  if (failed.length) console.log(`\nThese checks have another result:\n${failed.join('\n')}`)
}
console.log(`\n${rounds} ${rounds === 1 ? 'round' : 'rounds'} in ${Math.round((now() - begin) / 1000)} s (${Object.entries(seconds).map(([name, s]) => `${name} ${s}`).join(', ')}). ${computer.processor}, load ${os.loadavg()[0].toFixed(0)}.`)
for (const [name, data] of Object.entries(shown)) for (const one of data.packages) {
  if (one.processor !== computer.processor) console.log(`${name}: the saved times of ${one.name} are from another computer: ${one.processor}.`)
  else if (Math.abs(computer.pace / one.pace - 1) > 0.1) console.log(`${name}: the computer needs ${show(computer.pace)} ms for fixed work now, and ${show(one.pace)} ms when ${one.name} was measured. Do not compare them.`)
}

if (save) {
  for (const [name, data] of Object.entries(measured)) {
    const all = withSaved(name, data)
    // Four digits are enough, and one line for each round makes a change easy to see.
    const short = (key, value) => (typeof value === 'number' && !Number.isInteger(value) ? Number(value.toPrecision(4)) : value)
    const rows = (list, deep) => (deep ? `[\n${list.map((one) => rows(one, deep - 1)).join(',\n')}\n]` : JSON.stringify(list, short))
    const lines = Object.entries(all).map(([key, value]) => `"${key}": ${rows(value, key === 'results' ? 3 : 1)}`)
    fs.writeFileSync(path.join(ROOT, 'measure/results', `${name}.json`), `{\n${lines.join(',\n')}\n}\n`)
  }
  for (const script of ['report.mjs', 'charts.mjs']) execFileSync('node', [path.join(ROOT, 'measure', script)], { stdio: ['ignore', 'ignore', 'inherit'] })
  console.log('Saved in measure/results, README.md, docs/BENCHMARKS.md and docs/charts.')
}
