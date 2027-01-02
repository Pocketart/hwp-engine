// The realistic work of measure/work/scenes.mjs: what a person does with the editor, from the key or the click to the screen. It needs
// the finished editor beside the package, in ../rhwp-studio/dist. So it runs only with `--case work`.
//
// The times are only good if nothing else works. So one browser works at a time, and the programs take turns: a part with the first one,
// then the same part with the next one. Each part waits until the computer is quiet. If other programs worked beside it, it is measured
// again. The quick case has four browsers, because it only looks for faults and large differences. With a slow processor, only the quick
// parts run, and each scene has one.
//
// WORK_PARTS are the only parts to do. WORK_KEEP is a folder for the result of each part, and a part that is there is not measured again.
// Delete the file of a part to measure only this part again. WORK_MINUTES stops before a part that would end later. Then run the same
// command again, until all parts are there. WORK_LANES is the number of browsers, and WORK_SHOTS a folder for pictures of the pasted tables.
import { fork } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { ROOT } from '../browser.mjs'
import { photosOf } from '../work/documents.mjs'
import { MAIN, PARTS, SCENES } from '../work/scenes.mjs'
import { LIMIT, between, watch } from '../work/quiet.mjs'
import { startChrome } from '../work/stage.mjs'

export const where = 'editor'
/** It has many steps, so one round is enough. Nobody runs it without its name. */
export const rounds = 1
export const named = true
export const documents = [{ name: 'waste', title: 'Waste plan', file: 'samples/issue10455/cheonan-waste-plan-full-252p.hwp' }]
export const RATES = [1, 4]

/** The numbers of a list of times. A person sees a step of more than 50 ms, and waits for one of more than 100 ms. */
export function numbers(times) {
  if (!times?.length) return undefined
  const sorted = [...times].sort((a, b) => a - b)
  const at = (part) => sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * part))]
  return { count: sorted.length, median: at(0.5), slow: at(0.95), worst: sorted.at(-1), over50: sorted.filter((ms) => ms > 50).length, over100: sorted.filter((ms) => ms > 100).length }
}

/** The browsers that work at the same time. Times that are saved come from one browser. */
export const lanes = (quick) => Number(process.env.WORK_LANES ?? (quick ? Math.max(1, Math.min(4, Math.floor(os.cpus().length / 3))) : 1))
/** About how many seconds a part needs, with its browser. */
const needed = ({ seconds, slow }, rate) => (rate > 1 ? slow : seconds) + 3
/** The checks that run at the same time. One of them can need some GB for a long report. */
const CHECKS = Math.max(1, Math.min(os.cpus().length - 4, Math.floor(os.totalmem() / 2 ** 32)))
/** The parts that can wait for their check. A check needs no quiet computer, so most of them run after the last part. */
const LATER = 24
/** The seconds that a part waits for a quiet computer. */
const WAIT = 90
const results = new Map()

/**
 * Does one part in a new browser, and looks at the other programs while the person works. Gives their work, and `check`, which compares
 * the saved documents and gives the result. `leave` ends the part without a check.
 */
function work({ folder, name, size, rate }, { mark }) {
  return new Promise((done, failed) => {
    const lane = fork(path.join(ROOT, 'measure/work/lane.mjs'), [folder, ...(process.env.WORK_SHOTS ? [process.env.WORK_SHOTS] : [])])
    let from, result
    const ended = new Promise((ready) => lane.on('exit', () => ready(result ?? { name, size, rate, steps: {}, facts: {}, pause: 0, others: 0, names: [], seconds: [], cannot: [], problems: ['The browser stopped'] })))
    lane.on('error', failed)
    lane.on('message', async (message) => {
      if (message === 'ready') { from = await mark(); lane.send({ name, size, rate }) }
      else if (message === 'worked') {
        const state = between(from, await mark())
        done({ ...state, leave: () => lane.disconnect(), check: async () => { if (lane.connected) lane.send('check'); return { ...await ended, size, ...state } } })
      } else { result = message; lane.disconnect() }
    })
    ended.then((stopped) => done({ others: 0, names: [], leave() {}, check: () => stopped }))
  })
}

/** Measures the parts that are not there, for all packages. */
async function measure({ packages, quick, turn, jobs }) {
  const count = lanes(quick)
  const from = performance.now()
  const left = process.env.WORK_MINUTES ? () => Number(process.env.WORK_MINUTES) * 60 - (performance.now() - from) / 1000 : () => Infinity
  // The programs do each part one directly after the other, and each time another one is the first.
  const open = jobs.flatMap((job, n) => (n % 2 ? [...packages].reverse() : packages).map((folder) => ({ ...job, folder }))).filter((job) => {
    const file = fileOf(job, turn)
    if (!results.has(keyOf(job, turn)) && file && fs.existsSync(file)) results.set(keyOf(job, turn), JSON.parse(fs.readFileSync(file, 'utf8')))
    return !results.has(keyOf(job, turn))
  })
  if (open.some(({ name }) => name.startsWith('photos'))) {
    // All browsers use these files, so one browser makes them first.
    const browser = await startChrome()
    await photosOf(await browser.newPage(), 42)
    await browser.close()
  }
  if (open.length && count === 1) console.error(`${open.length} parts, about ${Math.ceil(open.reduce((sum, { seconds }) => sum + seconds, 0) / 60)} minutes`)
  const watched = await watch()
  const lane = async () => {
    const waiting = []
    const check = async () => {
      for (let one; (one = waiting.shift());) {
        const { job, done } = one
        const result = await done.check()
        console.error(`  ${titleOf(job)}, ${result.seconds.join(' + ')} s, others ${result.others.toFixed(2)}${result.problems.length ? `, ${result.problems.length} faults` : ''}`)
        results.set(keyOf(job, turn), result)
        if (fileOf(job, turn)) fs.writeFileSync(fileOf(job, turn), JSON.stringify(result))
      }
    }
    const checkAll = () => Promise.all(Array.from({ length: CHECKS }, check))
    for (let job; (job = open.find((one) => one.seconds < left())) && !open.stopped;) {
      open.splice(open.indexOf(job), 1)
      // All other work on the computer waits for this, so a busy computer ends it soon.
      if (count === 1 && !await watched.quiet(Math.min(WAIT, left() - job.seconds))) { open.push(job); open.stopped = true; break }
      const done = await work(job, watched)
      if (count > 1 || done.others < LIMIT) {
        waiting.push({ job, done })
        if (count > 1 || waiting.length === LATER) await checkAll()
        continue
      }
      console.error(`  ${titleOf(job)}, others ${done.others.toFixed(2)}: not quiet (${done.names.join(', ')}), so it is measured again`)
      done.leave()
      // It comes again after the other parts, three times at most.
      if (open.push(job), (job.again = (job.again ?? 0) + 1) === 3) open.stopped = true
    }
    if (count === 1 && waiting.length) console.error('All parts are measured. The checks need no quiet computer.')
    await checkAll()
  }
  await Promise.all(Array.from({ length: Math.min(count, open.length) }, lane))
  await watched.end()
  if (open.length) { console.error(`${open.length} parts are left. Run the same command again${process.env.WORK_KEEP ? '' : ' with WORK_KEEP'}.`); process.exit(3) }
}
const titleOf = ({ folder, name, rate }) => `${path.basename(path.dirname(folder))} ${name} ${rate}x`
const keyOf = ({ folder, name, rate, size }, turn) => [folder, name, rate, size, turn].join(' ')
function fileOf({ folder, name, rate, size }, turn) {
  if (!process.env.WORK_KEEP) return undefined
  const keep = path.join(process.env.WORK_KEEP, folder.replaceAll(path.sep, '_'))
  fs.mkdirSync(keep, { recursive: true })
  return path.join(keep, `${name}-${rate}-${size}${turn ? `-${turn + 1}` : ''}.json`)
}

/** One round of a package. The first package of a round measures all of them, because they take turns. */
export async function round({ folder, packages = [folder], quick, turn = 0 }) {
  for (const one of packages) if (!fs.existsSync(path.join(one, '../rhwp-studio/dist/index.html'))) throw new Error(`There is no finished editor in ${path.join(one, '../rhwp-studio/dist')}. Run npm run build in rhwp-studio.`)
  const only = process.env.WORK_PARTS?.split(',')
  const jobs = PARTS.filter((one) => (only ? only.includes(one.name) || only.includes(one.scene) : !quick || one.quick))
    .flatMap((one) => RATES.filter((rate) => rate === 1 || (!quick && one.quick)).map((rate) => ({ name: one.name, rate, size: quick || one.small || rate > 1 ? 'quick' : 'full', seconds: needed(one, rate) })))
    .sort((a, b) => (lanes(quick) > 1 ? b.seconds - a.seconds : a.seconds - b.seconds))
  await measure({ packages, quick, turn, jobs })
  const mineOf = jobs.map((job) => results.get(keyOf({ ...job, folder }, turn)))
  const scenes = {}
  for (const scene of Object.keys(SCENES)) for (const rate of RATES) {
    const mine = mineOf.filter((one) => one.rate === rate && PARTS.find(({ name }) => name === one.name).scene === scene)
    if (!mine.length) continue
    // A time counts only if the result is right. So a part with a fault gives no numbers.
    const right = mine.filter((one) => !one.problems.length)
    const steps = {}
    for (const one of right) for (const [kind, times] of Object.entries(one.steps)) (steps[kind] ??= []).push(...times)
    ;(scenes[scene] ??= {})[rate] = {
      parts: [right.length, mine.length], main: numbers(MAIN[scene].flatMap((kind) => steps[kind] ?? [])), pause: right.length ? Math.max(...right.map((one) => one.pause)) : undefined,
      steps: Object.fromEntries(Object.entries(steps).map(([kind, times]) => [kind, numbers(times)])),
      problems: mine.flatMap((one) => one.problems.map((text) => `${one.name}: ${text}`)), cannot: [...new Set(mine.flatMap((one) => one.cannot))],
      facts: Object.fromEntries(right.filter((one) => Object.keys(one.facts).length).map((one) => [one.name, one.facts])),
    }
  }
  return { size: quick ? 'quick' : 'full', lanes: lanes(quick), others: Object.fromEntries(mineOf.map(({ name, rate, others }) => [`${name} ${rate}x`, Math.round(others * 100) / 100])), scenes }
}

/** What a comparison of two builds looks at. */
export const values = ({ scenes }) => Object.entries(scenes).flatMap(([scene, rates]) => Object.entries(rates).flatMap(([rate, { steps }]) =>
  Object.entries(steps).filter(([kind]) => !kind.includes(':')).map(([kind, { median }]) => [`${SCENES[scene]}, ${kind}${rate > 1 ? ', slow processor' : ''}`, median])))
/** All that was wrong. */
export const problems = ({ scenes }) => Object.entries(scenes).flatMap(([scene, rates]) => Object.entries(rates).flatMap(([rate, one]) => one.problems.map((text) => `${SCENES[scene]}, ${rate}x: ${text}`)))
