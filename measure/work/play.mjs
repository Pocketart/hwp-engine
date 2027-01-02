// Plays one part of the work: it takes the time of each step, and then compares each saved document with what it must be.
import { execFileSync } from 'node:child_process'
import fs from 'node:fs'
import { fileFor } from './documents.mjs'
import { textOf } from './keys.mjs'
import { WORDS } from './person.mjs'
import { differences, every, linesOf, onEachOther, readDocument, visible } from './reader.mjs'

/** WORK_TRACE=1 prints each step when it is ready, to find out where a part stops. */
const trace = process.env.WORK_TRACE ? (...text) => console.error(`${(performance.now() / 1000).toFixed(1)} s`, ...text) : () => {}
const files = new Map()
/** The content of a file on the disk. A lane reads each file one time. */
/** The pictures in each file, also those of a background. */
const inside = new Map()
/** The texts that are on other texts in a file before the work. */
const covered = new Map()
async function contentOf(folder, file) {
  const bytes = typeof file === 'string' ? new Uint8Array(fs.readFileSync(file)) : file
  if (files.has(file)) return structuredClone(files.get(file))
  const { engine, paragraphs, pictures, free } = await readDocument(folder, bytes)
  covered.set(file, onEachOther(engine))
  free()
  inside.set(file, [...pictures.values()])
  if (typeof file === 'string') files.set(file, paragraphs)
  return structuredClone(paragraphs)
}
const signs = (text) => text.replace(/\s/g, '')
const count = (texts) => { const all = new Map(); for (const text of texts) all.set(text, (all.get(text) ?? 0) + 1); return all }
const picturesOf = (paragraphs) => new Set([...every(paragraphs)].flatMap(({ para }) => para.objects).filter((one) => one.kind === 'picture').map((one) => one.bytes))
const textsOf = (paragraphs) => count([...every(paragraphs)].map(({ para }) => signs(para.text)).filter((text) => text.length > 2))

/**
 * Does the part, and gives the times of its steps in ms, the longest time in which the page did not answer, what was wrong, and what
 * the program cannot do. `rate` makes the processor of the page slower. `shots` is a function that keeps a picture of the page, and
 * `kept` leaves the formats in the document, and `work` is a function that counts the work for some keys. It gets an action that gives the number of its keys.
 */
export async function play(part, { me, folder, size = 'full', rate = 1, kept = false, shots, work = (act) => act() }) {
  const { page } = me
  const steps = {}, facts = {}, problems = [], cannot = new Set()
  const saves = [], changes = [], speeds = []
  let base, opened
  let pause = 0
  const note = (kind, ...times) => (steps[kind] ??= []).push(...times)
  let whole = false
  /** Only the work with a time is slow. Nobody waits for the preparation. */
  const measured = async (act) => {
    if (whole) return act()
    if (rate > 1) await me.throttle(rate)
    const from = await page.evaluate(() => performance.now())
    try { return await act() } finally {
      pause = Math.max(pause, await page.evaluate((from) => window.__watch.pause(from, performance.now()), from))
      if (rate > 1) await me.throttle(1)
    }
  }
  const c = {
    me, page, size, rate, kept, facts, note, folder,
    full: size === 'full', quick: size === 'quick', short: size === 'short',
    /** The first of three values for the full work, the second for the quick one and the third for the tests. */
    pick: (full, quick, short = quick) => ({ full, quick, short })[size],
    cannot: (what) => cannot.add(what),
    /** Takes the last time of a kind back, because the result was another one. */
    forget: (...kinds) => { for (const kind of kinds) { steps[kind]?.pop(); if (!steps[kind]?.length) delete steps[kind] } },
    /** Opens a file. Each check compares the document with this file and the changes after it. */
    async open(file) { await me.opened(file.path, file.pages); base = opened = file.path },
    /** Takes the document as it is now for the checks that follow. */
    async start() { base = (await me.save()).bytes },
    /** One action with its time. The time does not count if `still` finds that the action did something else. Then it gives null. */
    async step(kind, act, { name, still, ...options } = {}) {
      const time = await measured(() => me.step(act, options))
      trace(kind, name ?? '', time)
      if (still && !(await still())) return null
      if (time === undefined) problems.push(`${kind}${name ? `, ${name}` : ''}: the page shows no result`)
      else if (kind) { note(kind, time); if (name) note(`${kind}: ${name}`, time) }
      return time
    },
    /**
     * Types a text, and takes the time of each letter. Return has its own kind, because it moves all text below. Gives the text without
     * its mistakes. A person stops at the end of a word when the
     * page is more than ten seconds behind, and then the text is shorter.
     */
    async type(kind, script, each) {
      const from = await page.evaluate(() => window.__watch.inputs.length)
      const first = me.sent.length
      let typed = ''
      await measured(() => work(async () => {
        for (const word of script.match(/(?:\{[^}]*\}|[^\s{])*(?:\s+|$)/g).filter(Boolean)) {
          typed += word
          if (await me.write(word, each) > 10000) { cannot.add('show the letters as fast as a person types'); break }
        }
        await me.ready()
        await me.rest(150)
        return page.evaluate((from) => window.__watch.letters(from).length, from)
      }))
      const sent = me.sent.slice(first)
      if (each === undefined && sent.length > 1) speeds.push({ keys: sent.length - 1, ms: sent.at(-1) - sent[0], pause: Math.max(...sent.slice(1).map((at, i) => at - sent[i])) })
      const times = await page.evaluate((from) => window.__watch.letters(from), from)
      const lost = times.filter(([, time]) => time === null).length
      if (lost) problems.push(`${kind}: the page does not show ${lost} of ${times.length} keys`)
      for (const [key, time] of times) if (time !== null) note(key === 'Enter' ? 'new paragraph' : kind, time)
      return textOf(typed)
    },
    /** Opens a file, and gives the time from the choice of the file to its first page. */
    async openTimed(file) {
      base = opened = file.path
      const time = await measured(() => me.openTimed(file.path, file.pages))
      trace('opened', file.path, time)
      note('open', time)
      return time
    },
    count: (kind) => steps[kind]?.length ?? 0,
    /** The times of the steps of a kind after the first `from` ones. */
    times: (kind, from = 0) => (steps[kind] ?? []).slice(from),
    /** The middle time of the steps of a kind after the first `from` ones. */
    middle: (kind, from = 0) => { const list = (steps[kind] ?? []).slice(from).sort((a, b) => a - b); return list[list.length >> 1] },
    problem: (text) => problems.push(text),
    contentOf: (file) => contentOf(folder, file),
    /** The memory of the page in MB, as the computer counts it. */
    async memory() {
      const browser = await page.browser().target().createCDPSession()
      const { processInfo } = await browser.send('SystemInfo.getProcessInfo')
      await browser.detach()
      const sizes = processInfo.filter(({ type }) => type === 'renderer').map(({ id }) => { try { return Number(execFileSync('ps', ['-o', 'rss=', '-p', String(id)], { encoding: 'utf8' })) / 1024 } catch { return 0 } })
      return Math.round(Math.max(...sizes))
    },
    /** Work without preparation: all of it is slow, and a pause counts at each moment. */
    async whole(act) { return measured(async () => { whole = true; try { return await act() } finally { whole = false } }) },
    /** What the last step must have done to the document. The function gets the content before it, and the content of the saved file. */
    change: (act) => changes.push(act),
    /**
     * Saves the document for a check. `seen` also looks if the pages show each new letter. Without `empty`, a paragraph without text and
     * objects does not count. `pictures` also compares the picture files in the document. `known` has the faults that do
     * not stop the work: what the program cannot do, and the values of the cells that the check then does not compare. `cut` is the fault if
     * letters are below the paper, and `over` is the fault if letters are on other letters.
     */
    async keep(what, { how, seen = true, empty = true, pictures, known = [], cut, over } = {}) {
      const { time, bytes } = await me.save(how)
      trace('saved', what, bytes.length)
      const file = fileFor(`${saves.length}.hwp`)
      saves.push({ what, bytes, upto: changes.length, seen, empty, pictures, known, cut, over, base, opened })
      return { time, size: bytes.length, file, write: () => { fs.writeFileSync(file, bytes); return file } }
    },
    /** Keeps a picture of the page, if somebody wants to look at it. */
    shot: async (name) => shots?.(name, page),
  }
  try { await part.run(c) } catch (error) { problems.push(`The work stopped: ${String(error.stack ?? error).split('\n').slice(0, 3).join(' ').slice(0, 400)}`) }
  if (speeds.length) {
    // The real speed from the first key of each text to its last one, in words of five keys.
    const words = (list) => list.reduce((sum, one) => sum + one.keys, 0) / list.reduce((sum, one) => sum + one.ms, 0) * 12000
    facts.speed = { words: words(speeds), slowest: Math.min(...speeds.filter((one) => one.keys > 60).map((one) => words([one])), words(speeds)), pause: Math.max(...speeds.map((one) => one.pause)) }
    // A test must also pass on a slow computer. It counts the work, and not the time.
    if (size !== 'short' && facts.speed.words < WORDS * 0.95) problems.push(`The typing was too slow: ${facts.speed.words.toFixed(1)} words in a minute, and not ${WORDS.toFixed(0)}`)
  }
  const check = async () => {
    let from, wanted, own, before, done = 0
    const known = new Set() // a fault stays in each later save, so it counts one time
    for (const { what, bytes, upto, seen, empty, pictures, known: faults, cut, over, base: file } of saves) {
      try {
        if (file !== from) { from = file; wanted = await contentOf(folder, file); own = picturesOf(wanted); before = textsOf(wanted); known.clear() }
        const found = await readDocument(folder, bytes)
        for (; done < upto; done++) changes[done](wanted, found.paragraphs)
        const all = new Set()
        const compare = (how) => {
          const lines = (list) => linesOf(list, how).filter((line) => empty || !/^\s*P ""/.test(line))
          const [must, has] = [lines(wanted), lines(found.paragraphs)]
          const { lost, more } = differences(must, has)
          // The same things in another order: for example, two amounts that changed their cells.
          const moved = lost.length || more.length ? -1 : must.findIndex((line, i) => line !== has[i])
          if (moved >= 0) { lost.push(`not at its place: ${must[moved].trim()}`); more.push(`at this place: ${has[moved].trim()}`) }
          for (const line of [...lost, ...more]) all.add(line)
          return [lost, more].map((list) => list.filter((line) => !known.has(line)))
        }
        let fresh = compare()
        let must = wanted // the document whose texts a page must show
        for (const [fault, how] of faults) {
          if (!fresh.flat().length) break
          const others = compare(how)
          if (!others.flat().length) { cannot.add(fault); if (how.letters) must = found.paragraphs }
          fresh = others
        }
        for (const line of all) known.add(line)
        const words = (list, name) => (list.length ? [`${name} ${list.length}: ${list.slice(0, Number(process.env.WORK_LINES ?? 3)).map((line) => line.slice(0, Number(process.env.WORK_WIDE ?? 200))).join(' // ')}`] : [])
        if (fresh.flat().length) problems.push(`${what}: ${[...words(fresh[0], 'lost'), ...words(fresh[1], 'new')].join('. ')}`)
        if (pictures) {
          // Each picture is in the file one time with its own bytes, and a picture that left the document is not in the file.
          const now = picturesOf(wanted)
          const must = [...inside.get(file).filter((one) => now.has(one) || !own.has(one)), ...[...now].filter((one) => !own.has(one))]
          const { lost, more } = differences(must, [...found.pictures.values()])
          if (lost.length || more.length) problems.push(`${what}: the file has ${found.pictures.size} pictures and not ${must.length}. ${lost.length} are not there, and ${more.length} are there too often or without use`)
        }
        if (seen) {
          const { pages: each, below } = visible(found.engine)
          for (const [n, text] of each.entries()) each[n] = signs(text)
          const pages = each.join('')
          // A text can go over the end of a page. A row with several cells then has its first lines on one page, and the others on the next one.
          const onTwo = (one) => {
            let count = 0
            for (let n = 1; n < each.length; n++) {
              let at = one.length - 2
              while (at > 1 && each[n].includes(one.slice(at))) { if (each[n - 1].includes(one.slice(0, at))) { count++; break } at-- }
            }
            return count
          }
          const hidden = [...textsOf(must)].filter(([one, times]) => times > (before.get(one) ?? 0) && pages.split(one).length - 1 < times && pages.split(one).length - 1 + onTwo(one) < times).map(([one]) => one)
          if (below && cut) { cannot.add(cut); found.free(); continue }
          if (below) problems.push(`${what}: ${below} letters are below the paper`)
          const [old, now] = [covered.get(file), onEachOther(found.engine)]
          const unreadable = now.length > old.length ? differences(old, now).more : []
          if (unreadable.length && over) cannot.add(over)
          else if (unreadable.length) problems.push(`${what}: ${unreadable.length} texts are on other texts, for example ${unreadable[0].slice(0, 100)}`)
          if (hidden.length) problems.push(`${what}: no page shows ${hidden.length} texts, for example "${hidden[0].slice(0, 80)}"`)
        }
        found.free()
      } catch (error) { problems.push(`${what}: ${String(error.stack ?? error).split('\n').slice(0, 2).join(' ').slice(0, 300)}`); done = upto }
    }
  }
  return { steps, pause, facts, problems, get cannot() { return [...cannot] }, check, last: new Map(saves.map((one) => [one.opened, one.bytes])) }
}
