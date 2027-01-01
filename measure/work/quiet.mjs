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

/** Looks each second at the processor time of this program with all its children, and of all others. Programs with `names` are ours too. */
export async function watch(parts = []) {
  const first = new Map()
  const last = new Map()
  const ours = new Set([process.pid])
  const look = async (start) => {
    const all = await processes()
    for (const { pid, name } of all) if (parts.some((part) => name.includes(part))) ours.add(pid)
    for (let found = true; found;) { found = false; for (const { pid, parent } of all) if (ours.has(parent) && !ours.has(pid)) { ours.add(pid); found = true } }
    for (const one of all) { if (!first.has(one.pid)) first.set(one.pid, start ? one.used : 0); last.set(one.pid, one) }
  }
  await look(true)
  const [from, work] = [performance.now(), busy()]
  let open = true
  const looks = (async () => { while (open) { await wait(1000); if (open) await look() } })()
  return async () => {
    open = false
    await look()
    const [seconds, all] = [(performance.now() - from) / 1000, busy() - work]
    await looks
    const used = [...last.values()].map((one) => ({ ...one, used: one.used - first.get(one.pid) }))
    const mine = used.filter(({ pid }) => ours.has(pid)).reduce((sum, one) => sum + one.used, 0)
    const theirs = used.filter(({ pid }) => !ours.has(pid)).reduce((sum, one) => sum + one.used, 0)
    const names = used.filter(({ pid, used }) => !ours.has(pid) && used / seconds > 0.05).sort((a, b) => b.used - a.used).slice(0, 4).map(({ name, used }) => `${name} ${(used / seconds).toFixed(2)}`)
    // A short program can start and end between two looks. Then only the processors know of its work.
    return { others: theirs / seconds + Math.max(0, (all - mine - theirs) / seconds - BASE), names }
  }
}

/** Waits until the computer was quiet for ten seconds. Gives false if this takes longer than `limit` seconds. */
export async function quiet(limit) {
  for (const from = performance.now(); performance.now() - from < limit * 1000;) {
    const end = await watch()
    await wait(10000)
    const { others, names } = await end()
    if (others < LIMIT) return true
    console.error(`  waits: other programs use ${others.toFixed(1)} processors (${names.join(', ')})`)
  }
  return false
}

if (process.argv[1]?.endsWith('quiet.mjs')) {
  const beside = process.argv[2] === '--beside'
  const end = await watch(beside ? process.argv[3].split(',') : [])
  if (beside) for await (const _ of process.stdin) { /* Only its end counts. */ }
  else await wait(Number(process.argv[2] ?? 10) * 1000)
  const { others, names } = await end()
  console.log(beside ? JSON.stringify({ others: Math.round(others * 100) / 100, names }) : `${others.toFixed(2)} ${names.join(', ')}`)
}
