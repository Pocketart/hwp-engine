// The realistic work of measure/work/scenes.mjs: what a person does with the editor, from the key or the click to the screen. It needs
// the finished editor beside the package, in ../rhwp-studio/dist. So it runs only with `--case work`.
//
// Some browsers work at the same time, each one in its own process. WORK_LANES is their number, WORK_PARTS are the only parts to do, and
// WORK_SHOTS is a folder for pictures of the pasted tables. WORK_KEEP is a folder for the results of each part: a part that is there
// is not measured again. So the complete case can have several short runs.
import { fork } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { ROOT } from '../browser.mjs'
import { photosOf } from '../work/documents.mjs'
import { MAIN, PARTS, SCENES } from '../work/scenes.mjs'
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

export async function round({ folder, quick }) {
  if (!fs.existsSync(path.join(folder, '../rhwp-studio/dist/index.html'))) throw new Error(`There is no finished editor in ${path.join(folder, '../rhwp-studio/dist')}. Run npm run build in rhwp-studio.`)
  const only = process.env.WORK_PARTS?.split(',')
  // A part takes three minutes with a slow processor, so it is shorter there.
  const jobs = PARTS.filter((one) => (only ? only.includes(one.name) || only.includes(one.scene) : !quick || one.quick))
    .flatMap(({ name, seconds, fast }) => RATES.filter((rate) => rate === 1 || (!quick && !fast)).map((rate) => ({ name, rate, size: quick || rate > 1 ? 'quick' : 'full', seconds })))
    .sort((a, b) => b.seconds - a.seconds)
  const results = []
  const keep = process.env.WORK_KEEP && path.join(process.env.WORK_KEEP, folder.replaceAll(path.sep, '_'))
  const fileOf = ({ name, rate, size }) => path.join(keep, `${name}-${rate}-${size}.json`)
  if (keep) {
    fs.mkdirSync(keep, { recursive: true })
    for (const job of jobs.splice(0)) if (fs.existsSync(fileOf(job))) results.push(JSON.parse(fs.readFileSync(fileOf(job), 'utf8'))); else jobs.push(job)
  }
  const count = Math.min(jobs.length, Number(process.env.WORK_LANES ?? Math.max(1, Math.min(4, Math.floor(os.cpus().length / 3)))))
  if (jobs.some(({ name }) => name.startsWith('photos'))) {
    // The browsers share these files, so one of them makes them first.
    const browser = await startChrome()
    await photosOf(await browser.newPage(), 42)
    await browser.close()
  }
  await Promise.all(Array.from({ length: count }, () => new Promise((done, failed) => {
    const lane = fork(path.join(ROOT, 'measure/work/lane.mjs'), [folder, ...(process.env.WORK_SHOTS ? [process.env.WORK_SHOTS] : [])])
    let job
    lane.on('error', failed)
    lane.on('exit', () => { if (job) results.push({ ...job, steps: {}, facts: {}, pause: 0, cannot: [], problems: ['The browser stopped'] }); done() })
    lane.on('message', (result) => {
      if (result !== 'ready') { results.push(result); if (keep) fs.writeFileSync(fileOf(job), JSON.stringify(result)); job = undefined; console.error(`  ${result.name} ${result.rate}x, ${result.seconds.join(' + ')} s${result.problems.length ? `, ${result.problems.length} faults` : ''}`) }
      job = jobs.shift()
      if (job) lane.send(job)
      else lane.disconnect()
    })
  })))
  const scenes = {}
  for (const scene of Object.keys(SCENES)) for (const rate of RATES) {
    const mine = results.filter((one) => one.rate === rate && PARTS.find(({ name }) => name === one.name).scene === scene)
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
  return { size: quick ? 'quick' : 'full', lanes: count, scenes }
}

/** What a comparison of two builds looks at. */
export const values = ({ scenes }) => Object.entries(scenes).flatMap(([scene, rates]) => Object.entries(rates).flatMap(([rate, { steps }]) =>
  Object.entries(steps).filter(([kind]) => !kind.includes(':')).map(([kind, { median }]) => [`${SCENES[scene]}, ${kind}${rate > 1 ? ', slow processor' : ''}`, median])))
/** All that was wrong. */
export const problems = ({ scenes }) => Object.entries(scenes).flatMap(([scene, rates]) => Object.entries(rates).flatMap(([rate, one]) => one.problems.map((text) => `${SCENES[scene]}, ${rate}x: ${text}`)))
