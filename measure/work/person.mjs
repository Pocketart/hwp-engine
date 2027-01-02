// A person who works in an editor: keys, mouse, clipboard and the buttons of the toolbar. It uses only what a person can see, so it
// works in this fork and in rhwp, and in the finished editor as well as in the one for development.
import { chance, stepsOf } from './keys.mjs'
import { watch } from './watch.mjs'

const MAC = process.platform === 'darwin'
const wait = (ms) => new Promise((ready) => setTimeout(ready, ms))
/** How fast the person types in all realistic work, in words of five keys in a minute. The tests and the script for HWP take it from here. */
export const WORDS = 200
/** The time between two keys in ms: at the normal speed, and for a text that a person types in a hurry. */
export const PACE = 60000 / WORDS / 5
export const FAST = 40
const MODIFIERS = { alt: 1, control: 2, meta: 4, shift: 8 }
const KEYS = { Enter: ['Enter', 13, '\r'], Tab: ['Tab', 9], Backspace: ['Backspace', 8], Delete: ['Delete', 46], Escape: ['Escape', 27], F3: ['F3', 114], F5: ['F5', 116],
  ArrowLeft: ['ArrowLeft', 37], ArrowUp: ['ArrowUp', 38], ArrowRight: ['ArrowRight', 39], ArrowDown: ['ArrowDown', 40], Home: ['Home', 36], End: ['End', 35],
  PageUp: ['PageUp', 33], PageDown: ['PageDown', 34], ' ': ['Space', 32, ' '], '.': ['Period', 190, '.'], ',': ['Comma', 188, ','], '-': ['Minus', 189, '-'],
  '(': ['Digit9', 57, '('], ')': ['Digit0', 48, ')'], ':': ['Semicolon', 186, ':'], '%': ['Digit5', 53, '%'], '/': ['Slash', 191, '/'], '[': ['BracketLeft', 219, '['], ']': ['BracketRight', 221, ']'] }
/** A Mac does not copy, paste or undo for the keys of a test. The browser must get the command together with the key. */
const COMMANDS = { KeyA: 'selectAll', KeyC: 'copy', KeyV: 'paste', KeyX: 'cut' }

export async function person(page, { seed = 7, pace = PACE, server } = {}) {
  const cdp = await page.createCDPSession()
  await page.evaluateOnNewDocument(watch)
  const random = chance(seed)
  const scroll = '#scroll-container'
  let next = 0 // the time of the next key
  const waiting = new Set() // the keys that the page did not take yet
  /** The bytes of the last saved file. The page sends them to the server of the lane, because the browser sends large texts slowly. */
  const bytes = async () => {
    const came = server.next()
    await page.evaluate((url) => fetch(url, { method: 'POST', body: window.__watch.saved.at(-1), mode: 'no-cors' }), `${server.origin}/saved`)
    return came
  }
  const me = {
    page, cdp, wait, server,
    /** Opens the editor, and waits until it shows a page. */
    async start(url) {
      await page.goto(url, { waitUntil: 'domcontentloaded' })
      await page.waitForFunction(() => document.querySelector('#scroll-content canvas, #scroll-content .blank-page'), { timeout: 60000 })
      await me.rest()
    },
    /** Waits until the editor has done all work: no frame changes for a time. */
    async rest(quiet = 250, limit = 30000) {
      await page.evaluate(async (quiet, limit) => {
        const w = window.__watch
        const from = performance.now()
        let count = w.frames.length, since = from
        while (performance.now() - from < limit) {
          await new Promise((next) => setTimeout(next, 40))
          const real = w.frames.slice(count).some((one) => one.page || one.pause > 25)
          count = w.frames.length
          if (real) since = performance.now()
          else if (performance.now() - since >= quiet) return
        }
      }, quiet, limit)
    },
    throttle: (rate) => cdp.send('Emulation.setCPUThrottlingRate', { rate }),
    /** Opens a file, and gives the time from the choice of the file to its first page on the screen. */
    async openTimed(file, pages) {
      const from = await page.evaluate(() => window.__watch.inputs.length)
      await (await page.$('#file-input')).uploadFile(file)
      // The question about the fonts of the document. A person answers it one time.
      const answer = setInterval(() => page.evaluate(() => [...document.querySelectorAll('.modal-overlay button')]
        .find((one) => one.offsetWidth && /대체 글꼴로 보기|그대로 보기|substitute fonts/i.test(one.textContent))?.click()).catch(() => {}), 100)
      try {
        return await page.evaluate(async (from, pages, scroll) => {
          const w = window.__watch
          const next = () => new Promise((done) => setTimeout(done, 4))
          const start = performance.now()
          const change = () => w.inputs.slice(from).find(([kind]) => kind === 'change')
          while (!change() || document.querySelector(scroll).scrollHeight < pages * 700 || document.querySelector('#file-input').files.length) {
            if (performance.now() - start > 90000) throw new Error('The editor does not open the file')
            await next()
          }
          const ready = performance.now()
          let frame
          while (!frame && performance.now() - ready < 3000) { frame = w.frames.find((one) => one.page && one.end >= ready); await next() }
          return (frame ?? w.frames.findLast((one) => one.page)).end - change()[1]
        }, from, pages, scroll)
      } finally { clearInterval(answer) }
    },
    async opened(file, pages) {
      await me.openTimed(file, pages)
      await me.rest(600)
    },
    /** One key with its modifiers, for example `press('b', 'mod')`. `mod` is Command on a Mac and Control on another computer. */
    press: (key, ...held) => me.send(key, held),
    send(key, held, same = {}) {
      const modifiers = held.reduce((sum, one) => sum + MODIFIERS[one === 'mod' ? (MAC ? 'meta' : 'control') : one], 0)
      const letter = /^[a-z]$/i.test(key)
      const digit = /^[0-9]$/.test(key)
      const [code, number, text] = letter ? [`Key${key.toUpperCase()}`, key.toUpperCase().charCodeAt(0), key] : digit ? [`Digit${key}`, key.charCodeAt(0), key] : KEYS[key] ?? [undefined, 0, key]
      const writes = text && !held.some((one) => one !== 'shift')
      const command = held.includes('mod') && !held.includes('shift') && !held.includes('alt') && MAC ? COMMANDS[code] : undefined
      const shift = held.includes('shift') && letter ? key.toUpperCase() : key
      const event = { key: shift, code, windowsVirtualKeyCode: number, modifiers }
      const down = cdp.send('Input.dispatchKeyEvent', { type: writes ? 'keyDown' : 'rawKeyDown', ...event, ...same, ...(writes ? { text, unmodifiedText: text } : {}), ...(command ? { commands: [command] } : {}) })
      const up = cdp.send('Input.dispatchKeyEvent', { type: 'keyUp', ...event })
      return Promise.all([down, up])
    },
    /** If the person waits until a syllable is ready before Return or Tab. This is only for a program that does the key two times. */
    confirms: false,
    async times(count, key, ...held) { for (let i = 0; i < count; i++) await me.press(key, ...held) },
    /** One step of `stepsOf`. */
    async stroke({ key, insert, commit, compose, back, silent }) {
      const sent = []
      // Return or Tab directly after a Korean syllable. Chrome on a Mac sends the key before it confirms the syllable, and again after it. These
      // events have the same time. Only the last key up is the one of the person.
      const same = commit && key && KEYS[key]?.[0] === key && !me.confirms ? { timestamp: (performance.timeOrigin + performance.now()) / 1000 } : {}
      const twice = (type, number) => same.timestamp && sent.push(cdp.send('Input.dispatchKeyEvent', { ...same, type, windowsVirtualKeyCode: number, key, code: key }))
      twice('rawKeyDown', 229)
      if (insert) return cdp.send('Input.insertText', { text: `${commit ?? ''}${insert}` })
      if (commit !== undefined || compose !== undefined) {
        if (!silent && !key) sent.push(cdp.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', windowsVirtualKeyCode: 229, key: 'Process', code: back ? 'Backspace' : 'KeyA' }))
        if (commit) sent.push(cdp.send('Input.insertText', { text: commit }))
        if (compose !== undefined) sent.push(cdp.send('Input.imeSetComposition', { text: compose, selectionStart: compose.length, selectionEnd: compose.length }))
        if (!silent && !key) sent.push(cdp.send('Input.dispatchKeyEvent', { type: 'keyUp', windowsVirtualKeyCode: 229, key: 'Process', code: back ? 'Backspace' : 'KeyA' }))
      }
      twice('keyUp', KEYS[key]?.[1])
      if (key) sent.push(me.send(key, [], same))
      await Promise.all(sent)
    },
    /**
     * Presses the keys for a text at the speed of a person, with `each` ms for a key. The small pauses come from the fixed seed.
     * Return is a key as all others, without a pause before it. It does not wait for the page. Gives how long the page already works on the oldest key.
     */
    async write(script, each = pace) {
      next = Math.max(next, performance.now() - each)
      for (const step of stepsOf(script)) {
        // A person is a little irregular, and waits longer after some words. The average is `each`.
        if (!step.silent) next += each * (0.69 + 0.6 * random()) + (step.key === ' ' && random() < 0.06 ? each : 0)
        const left = next - performance.now()
        if (left > 0) await wait(left)
        const key = { at: performance.now() }
        if (!step.silent) me.sent.push(key.at)
        key.done = me.stroke(step).finally(() => waiting.delete(key))
        waiting.add(key)
      }
      const [oldest] = waiting
      return oldest ? performance.now() - oldest.at : 0
    },
    /** When each key of `write` went to the page. */
    sent: [],
    /** Waits until the page has all keys. */
    ready: () => Promise.all([...waiting].map(({ done }) => done)),
    async type(script, each) { await me.write(script, each); await me.ready() },
    async click(x, y, count = 1, ...held) {
      const modifiers = held.reduce((sum, one) => sum + MODIFIERS[one], 0)
      await cdp.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y, modifiers })
      for (let i = 1; i <= count; i++) {
        await cdp.send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', buttons: 1, clickCount: i, modifiers })
        await cdp.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: i, modifiers })
      }
    },
    async drag(from, to, moves = 12) {
      await cdp.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: from.x, y: from.y })
      await cdp.send('Input.dispatchMouseEvent', { type: 'mousePressed', x: from.x, y: from.y, button: 'left', buttons: 1, clickCount: 1 })
      for (let i = 1; i <= moves; i++) {
        await wait(16)
        await cdp.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: from.x + ((to.x - from.x) * i) / moves, y: from.y + ((to.y - from.y) * i) / moves, button: 'left', buttons: 1 })
      }
      await cdp.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: to.x, y: to.y, button: 'left', clickCount: 1 })
    },
    /** The boxes of the selected letters or cells on the screen, and of the caret. */
    marks: () => page.evaluate(() => {
      const boxes = (query) => [...document.querySelectorAll(query)].filter((one) => one.offsetWidth).map((one) => { const { x, y, width, height } = one.getBoundingClientRect(); return { x, y, width, height } })
      return { text: boxes('.selection-highlight'), cells: boxes('.cell-selection-highlight'), caret: boxes('.caret')[0] }
    }),
    view: () => page.evaluate((scroll) => { const { x, y, width, height } = document.querySelector(scroll).getBoundingClientRect(); return { x, y, width, height } }, scroll),
    /** Waits until the pages do not move, and gives their place. */
    still: () => page.evaluate(async (scroll) => {
      const view = document.querySelector(scroll)
      for (let last = NaN, same = 0; same < 20;) { await new Promise(requestAnimationFrame); same = view.scrollTop === last ? same + 1 : 0; last = view.scrollTop }
      return view.scrollTop
    }, scroll),
    /** Turns the wheel of the mouse over the pages. */
    async wheel(way) {
      const { x, y, width, height } = await me.view()
      await cdp.send('Input.dispatchMouseEvent', { type: 'mouseWheel', x: x + width / 2, y: y + height / 2, deltaX: 0, deltaY: way })
    },
    /**
     * Finds a text with the search of the editor, as a person does, and moves it away from the edge of the window. The text is selected
     * then. Gives the places of its first and last letter on the screen, and its `top` in the document.
     */
    async find(text) {
      const open = () => page.waitForSelector('.find-dialog-input', { visible: true, timeout: 400 }).catch(() => false)
      await me.press('f', 'mod')
      // In rhwp the keys go nowhere after the window of the search closed. Then a person takes the menu.
      if (!await open()) { await me.menu('edit:find'); if (!await open()) throw new Error('The window of the search does not open') }
      await page.evaluate(() => { const field = document.querySelector('.find-dialog-input'); field.focus(); field.select() })
      await cdp.send('Input.insertText', { text })
      await me.press('Enter')
      await me.rest(150)
      await me.press('Escape')
      await me.rest(100)
      let { text: boxes } = await me.marks()
      if (!boxes.length) throw new Error(`The editor does not find "${text}"`)
      const view = await me.view()
      if (boxes[0].y < view.y + 130 || boxes.at(-1).y > view.y + view.height * 0.6) {
        await me.wheel(boxes[0].y - view.y - view.height * 0.35)
        await me.rest(150)
      }
      const scrolled = await me.still()
      boxes = (await me.marks()).text
      const [one, two] = [boxes[0], boxes.at(-1)]
      return { top: one.y + scrolled, scrolled, start: { x: one.x + 1, y: one.y + one.height / 2 }, end: { x: two.x + two.width + 1.5, y: two.y + two.height / 2 }, middle: { x: one.x + one.width / 2, y: one.y + one.height / 2 } }
    },
    /** Goes to a page with the dialog of the editor. */
    async goto(number) {
      await page.click('#sb-page')
      const field = await page.waitForSelector('.goto-panel input', { visible: true, timeout: 5000 })
      await field.evaluate((one) => { one.focus(); one.select() })
      await cdp.send('Input.insertText', { text: String(number) })
      await me.press('Enter')
    },
    /** Does an action, and gives the time until the page shows its result: the `page`, the `marks` of a selection, the `caret` or a `picture`. */
    async step(act, { shows = ['page'], several = false, limit = 20000, quiet = 120 } = {}) {
      const from = await page.evaluate(() => window.__watch.inputs.length)
      await act()
      const time = await page.evaluate((...values) => window.__watch.shown(...values), from, shows, several, limit)
      await me.rest(quiet)
      return time
    },
    /** The button of the toolbar. If it is in a closed part of the toolbar, this opens the part first. */
    async button(name) {
      const visible = () => page.evaluate((name) => { const { width, height } = document.querySelector(name)?.getBoundingClientRect() ?? {}; return width > 0 && height > 0 }, name)
      if (!await visible()) {
        for (const opener of name.includes('align') ? ['#btn-align', '#btn-style-overflow'] : ['#btn-tb-more']) if (await page.$(opener)) { await page.click(opener); break }
        await wait(60)
      }
      if (!await visible()) throw new Error(`The toolbar has no ${name}`)
      const { x, y } = await page.evaluate((name) => { const box = document.querySelector(name).getBoundingClientRect(); return { x: box.x + box.width / 2, y: box.y + box.height / 2 } }, name)
      return () => me.click(x, y)
    },
    /** Opens a palette, and gives the click on the color that is most similar. rhwp has only the window of the system for the color of letters. */
    async color(what, color) {
      const panel = { text: '#text-color-palette', highlight: '#highlight-palette' }[what]
      if (!await page.$(panel)) return { color: color?.toUpperCase(), act: async () => { await page.evaluate((color) => { const field = document.querySelector('#text-color-picker'); field.value = color; for (const kind of ['input', 'change']) field.dispatchEvent(new Event(kind, { bubbles: true })) }, color) } }
      await (await me.button({ text: '#btn-text-color', highlight: '#btn-highlight' }[what]))()
      await page.waitForSelector(panel, { visible: true, timeout: 3000 })
      const at = await page.evaluate((panel, color) => {
        const list = [...document.querySelectorAll(`${panel} ${color ? '.sb-hl-swatch' : 'button:not(.sb-hl-swatch)'}`)]
        const parts = (text) => text.match(/\d+/g).map(Number)
        const wanted = color && [1, 3, 5].map((i) => parseInt(color.slice(i, i + 2), 16))
        const far = (one) => parts(getComputedStyle(one).backgroundColor).slice(0, 3).reduce((sum, value, i) => sum + Math.abs(value - wanted[i]), 0)
        const best = color ? list.reduce((a, b) => (far(b) < far(a) ? b : a)) : list[0]
        const box = best.getBoundingClientRect()
        return { x: box.x + box.width / 2, y: box.y + box.height / 2, color: color && `#${parts(getComputedStyle(best).backgroundColor).slice(0, 3).map((value) => value.toString(16).padStart(2, '0')).join('')}`.toUpperCase() }
      }, panel, color)
      return { color: at.color, act: () => me.click(at.x, at.y) }
    },
    /** Another entry of a list of the toolbar, for example a font. */
    choose: (name, value) => page.evaluate((name, value) => {
      const list = document.querySelector(name)
      const wanted = [...list.options].find((one) => one.value === value || one.textContent.trim() === value)
      if (!wanted) throw new Error(`${name} has no ${value}`)
      list.focus(); list.value = wanted.value
      list.dispatchEvent(new Event('change', { bubbles: true }))
    }, name, value),
    /** An entry of the menus. */
    async menu(command) {
      const found = await page.evaluate((command) => { const item = document.querySelector(`#menu-bar [data-cmd="${command}"]`); item?.closest('.menu-item')?.querySelector('.menu-title')?.dispatchEvent(new MouseEvent('mousedown', { bubbles: true })); return item && !item.classList.contains('disabled') }, command)
      if (found) { await wait(30); await page.evaluate((command) => document.querySelector(`#menu-bar [data-cmd="${command}"]`).click(), command) }
      return found
    },
    /** What another program copied: a text, or a picture from the server of the lane. */
    clipboard: (...items) => page.evaluate((items) => window.__watch.ready(items), items),
    paste: () => page.evaluate(() => window.__watch.paste()),
    /** Saves the document as HWPX. The editor asks for some settings first. */
    async saveAs(command) {
      await me.menu(command)
      const ready = await page.waitForSelector('.modal-overlay .dialog-btn-primary', { visible: true, timeout: 1500 }).catch(() => undefined)
      await ready?.click()
    },
    /** Saves the document, and gives its bytes and the time. */
    async save(how = () => me.press('s', 'mod')) {
      const count = await page.evaluate(() => window.__watch.saved.length)
      const from = await page.evaluate(() => performance.now())
      await how()
      await page.waitForFunction((count) => window.__watch.saved.length > count, { timeout: 60000, polling: 10 }, count)
      const time = await page.evaluate((from) => performance.now() - from, from)
      await me.rest(150)
      return { time, bytes: await bytes() }
    },
  }
  return me
}
