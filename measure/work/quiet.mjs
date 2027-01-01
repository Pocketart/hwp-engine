// Finds out if the rest of the computer is quiet while a part runs. A build or a test of somebody else makes each step slower, and
// nobody sees it in the times.
//
//     node measure/work/quiet.mjs SECONDS          # shows how busy the computer is
//     node measure/work/quiet.mjs --beside NAMES   # the same until its input ends. Programs with these names are part of the work
import { execFile } from 'node:child_process'
import os from 'node:os'
import { promisify } from 'node:util'

/** The processors that all other programs can use together, on average. */
export const LIMIT = 0.5
/** The time that no program of the list has: macOS itself, and this check. Without any work on the computer it is this large. */
const BASE = 0.3
/** The seconds that the computer must be quiet before a part. */
const BEFORE = 10
const run = promisify(execFile)
const wait = (ms) => new Promise((ready) => setTimeout(ready, ms))
/** The seconds that all processors worked since the computer started. It also has the programs that ended between two looks. */
const busy = () => os.cpus().reduce((sum, { times }) => sum + times.user + times.nice + times.sys + times.irq, 0) / 1000

async function processes() {
  const { stdout } = await run('ps', ['-axo', 'pid=,ppid=,time=,comm='], { maxBuffer: 2 ** 26 })
  return stdout.split('\n').filter(Boolean).map((line) => {
    const [, pid, parent, time, name] = line.match(/^\s*(\d+)\s+(\d+)\s+(\S+)\s+(.*)$/)
    return { pid: Number(pid), parent: Number(parent), name: name.split('/').at(-1), used: time.replace('-', ':').split(':').reduce((sum, part) => sum * 60 + Number(part), 0) }
  })
}

/** The work of the other programs between two marks, in processors. */
export function between(from, to) {
  const seconds = (to.at - from.at) / 1000
  const [mine, theirs] = [to.mine - from.mine, to.theirs - from.theirs]
  const names = [...to.names].map(([name, used]) => [name, (used - (from.names.get(name) ?? 0)) / seconds]).filter(([, used]) => used > 0.05)
  // A short program can start and end between two looks. Then only the processors know of its work.
  return { others: theirs / seconds + Math.max(0, (to.busy - from.busy - mine - theirs) / seconds - BASE), names: names.sort(([, a], [, b]) => b - a).slice(0, 4).map(([name, used]) => `${name} ${used.toFixed(2)}`) }
}

/** Looks each second at the processor time of this program with all its children, and of all others. Programs with `parts` in their name are
 * ours too. */
export async function watch(parts = []) {
  const now = { mine: 0, theirs: 0, names: new Map() }
  const last = []
  let before, open = true
  const look = async () => {
    const all = await processes()
    const ours = new Set([process.pid, ...all.filter(({ name }) => parts.some((part) => name.includes(part))).map(({ pid }) => pid)])
    for (let found = true; found;) { found = false; for (const { pid, parent } of all) if (ours.has(parent) && !ours.has(pid)) { ours.add(pid); found = true } }
    for (const { pid, name, used } of all) {
      const more = before ? used - (before.get(pid) ?? 0) : 0
      if (ours.has(pid)) now.mine += more
      else if (more) { now.theirs += more; now.names.set(name, (now.names.get(name) ?? 0) + more) }
    }
    before = new Map(all.map(({ pid, used }) => [pid, used]))
    last.push({ at: performance.now(), busy: busy(), mine: now.mine, theirs: now.theirs, names: new Map(now.names) })
    if (last.length > BEFORE * 2) last.shift()
    return last.at(-1)
  }
  let looks = look()
  await looks
  /** The work of all programs until now. */
  const mark = () => (looks = looks.then(look))
  const all = (async () => { while (open) { await wait(1000); if (open) await mark() } })()
  return {
    mark,
    end: () => { open = false; return all },
    /** Waits until the computer was quiet for ten seconds. Gives false if this takes longer than `limit` seconds. */
    async quiet(limit) {
      for (let said = performance.now(), from = said; ; await wait(500)) {
        const first = last.findLast((one) => last.at(-1).at - one.at >= BEFORE * 1000)
        if (first && between(first, last.at(-1)).others < LIMIT) return true
        if (performance.now() - from > limit * 1000) return false
        if (!first || performance.now() - said < BEFORE * 1000) continue
        const { others, names } = between(first, last.at(-1))
        console.error(`  waits: other programs use ${others.toFixed(1)} processors (${names.join(', ')})`)
        said = performance.now()
      }
    },
  }
}

if (process.argv[1]?.endsWith('quiet.mjs')) {
  const beside = process.argv[2] === '--beside'
  const { mark, end } = await watch(beside ? process.argv[3].split(',') : [])
  const from = await mark()
  if (beside) for await (const _ of process.stdin) { /* Only its end counts. */ }
  else await wait(Number(process.argv[2] ?? 10) * 1000)
  const { others, names } = between(from, await mark())
  await end()
  console.log(beside ? JSON.stringify({ others: Math.round(others * 100) / 100, names }) : `${others.toFixed(2)} ${names.join(', ')}`)
}
