/**
 * Runs in the page of the editor before the editor starts. It notes each key and click, and each frame that shows a change.
 *
 * It knows nothing about the editor except the names of a few elements, which are the same in rhwp. All times are in ms of this page.
 */
export function watch() {
  if (window.__watch || !window.PerformanceObserver) return
  const w = window.__watch = { inputs: [], frames: [], saved: [] }
  const now = () => performance.now()

  // What changed since the last frame: the canvases, the selection, the caret and the pictures.
  let drawn = new Map()
  let marks = 0, caret = 0, picture = 0
  const painted = new WeakSet() // the pictures that a canvas showed before
  const note = (canvas) => {
    if (canvas.width < 300) return
    const at = now()
    const known = drawn.get(canvas)
    // The start of the last work on this canvas. Work of an earlier key and of this key can be in one frame.
    if (!known) drawn.set(canvas, { first: at, last: at })
    else known.last = at
  }
  for (const kind of ['CanvasRenderingContext2D', 'OffscreenCanvasRenderingContext2D']) {
    const made = window[kind]?.prototype
    if (!made) continue
    for (const name of ['fillText', 'strokeText', 'drawImage', 'putImageData', 'fill', 'stroke', 'fillRect', 'clearRect']) {
      const act = made[name]
      made[name] = function (...values) {
        note(this.canvas)
        const [image] = values
        if (name === 'drawImage' && image?.width > 200 && !image.getContext && !painted.has(image)) { painted.add(image); picture = now() }
        return act.apply(this, values)
      }
    }
  }
  new MutationObserver((changes) => {
    for (const { target } of changes) {
      const element = target.nodeType === 1 ? target : target.parentElement
      if (element?.closest?.('.selection-layer, .cell-selection-layer')) marks = now()
      else if (element?.closest?.('.caret, .caret-composition')) caret = now()
    }
  }).observe(document, { subtree: true, childList: true, attributes: true, attributeFilter: ['style', 'class', 'hidden'] })

  const channel = new MessageChannel()
  let begin = 0
  let last = { end: now() }
  const seen = new WeakSet() // pictures of the page outside the canvas
  channel.port1.onmessage = () => {
    const end = now()
    const frame = { begin, end }
    for (const [canvas, { last: at }] of drawn) {
      if (!canvas.isConnected) continue
      const box = canvas.getBoundingClientRect()
      if (box.bottom > 0 && box.top < innerHeight && box.width > 200) frame.page = Math.max(frame.page ?? 0, at)
    }
    drawn = new Map()
    if (marks) frame.marks = marks
    if (caret) frame.caret = caret
    if (picture && frame.page) { frame.picture = picture; picture = 0 }
    marks = caret = 0
    for (const image of document.querySelectorAll('#scroll-content img')) {
      if (seen.has(image) || !image.complete || !image.naturalWidth) continue
      seen.add(image)
      const box = image.getBoundingClientRect()
      if (box.bottom > 0 && box.top < innerHeight) frame.page = frame.picture = end
    }
    if (frame.page || frame.marks || frame.caret || end - last.end > 25) w.frames.push(frame)
    frame.pause = end - last.end
    last = frame
  }
  const tick = () => { begin = now(); channel.port2.postMessage(0); requestAnimationFrame(tick) }
  requestAnimationFrame(tick)

  for (const kind of ['keydown', 'input', 'compositionupdate', 'compositionend', 'mousedown', 'mousemove', 'mouseup', 'click', 'change', 'paste', 'copy', 'cut'])
    addEventListener(kind, (event) => { if (kind !== 'mousemove' || event.buttons) w.inputs.push([kind, event.timeStamp, now(), event.key]) }, true)

  /** If this key is the second event of the browser for one press. Both have the same time. */
  const twice = (inputs, i) => { const before = inputs.slice(0, i).findLast(([kind]) => kind === 'keydown'); return before?.[1] === inputs[i][1] && before[3] === inputs[i][3] }
  /** The first frame that shows a change of this kind after a time. */
  const frameAfter = (shows, time) => w.frames.find((one) => shows.some((kind) => one[kind] > time))
  /**
   * The time of an action in ms: from its first key or click to the end of the frame that shows its result. An action of several keys,
   * or a movement of the mouse, counts from the last one. Nothing if the page shows no result before the limit.
   */
  w.shown = async (from, shows, several, limit) => {
    for (const start = now(); now() - start < limit; await new Promise((next) => setTimeout(next, 4))) {
      const inputs = w.inputs.slice(from)
      const begins = inputs.filter(([kind]) => ['keydown', 'mousedown', 'mousemove', 'paste', 'change'].includes(kind))
      const first = several ? begins.at(-1) : begins[0]
      if (!first) continue
      const frame = frameAfter(shows, first[2])
      if (frame) return frame.end - first[1]
      // The last movement of the mouse can change nothing. Then the time is that of the last movement with a result.
      const shown = several && now() - first[2] > 300 && w.frames.findLast((one) => shows.some((kind) => one[kind] > begins[0][2]))
      if (shown) return shown.end - begins.findLast(([, , ready]) => ready < Math.max(...shows.map((kind) => shown[kind] ?? 0)))[1]
    }
  }
  /**
   * The keys of the text that was typed since an input: [the key, its time]. Return or Tab directly after a Korean syllable comes two
   * times from the browser, and it is one key of the person.
   */
  w.letters = (from) => {
    const times = []
    const inputs = w.inputs.slice(from)
    for (const [i, [kind, pressed, , key]] of inputs.entries()) {
      if (kind !== 'keydown' || twice(inputs, i)) continue
      let end = i + 1
      while (end < inputs.length && (inputs[end][0] !== 'keydown' || twice(inputs, end))) end++
      // The keyboard confirms a Korean syllable just before the next key. The page shows the syllable already, so nothing changes there.
      if (inputs[end - 1][0] === 'compositionend') {
        const confirmed = inputs.slice(i + 1, end).findLastIndex(([kind]) => kind === 'compositionupdate')
        if (confirmed > 0) end = i + 1 + confirmed
      }
      // Tab only moves the caret to the next cell.
      const frame = frameAfter(key === 'Tab' ? ['page', 'caret'] : ['page'], inputs[end - 1][2])
      times.push([key, frame ? frame.end - pressed : null])
    }
    return times
  }
  /** The longest time without a new frame. */
  w.pause = (from, to) => Math.max(0, ...w.frames.filter((one) => one.end > from && one.end <= to).map((one) => one.pause))

  /** The next paste gets these files or this text, as if another program had copied them. */
  w.ready = async (items) => {
    w.clipboard = new DataTransfer()
    for (const { text, url, name, type } of items) {
      if (text !== undefined) w.clipboard.setData('text/plain', text)
      else w.clipboard.items.add(new File([await (await fetch(url)).blob()], name, { type }))
    }
  }
  w.paste = () => { document.activeElement.dispatchEvent(new ClipboardEvent('paste', { clipboardData: w.clipboard, bubbles: true, cancelable: true })) }

  // The editor saves into this file, so no window of the system opens.
  window.showSaveFilePicker = async ({ suggestedName } = {}) => ({
    kind: 'file', name: suggestedName ?? 'work.hwp',
    queryPermission: async () => 'granted', requestPermission: async () => 'granted', isSameEntry: async () => false,
    getFile: async () => new File([w.saved.at(-1) ?? ''], suggestedName ?? 'work.hwp'),
    createWritable: async () => {
      const parts = []
      return { write: async (part) => { parts.push(part?.data ?? part) }, close: async () => { w.saved.push(new Blob(parts)) }, abort: async () => {} }
    },
  })
}
