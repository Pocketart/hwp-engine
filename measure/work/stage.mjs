// Starts the browser for the work: the page of an editor, and a small server for its files, the photos and the saved documents.
import fs from 'node:fs'
import http from 'node:http'
import path from 'node:path'
import { createRequire } from 'node:module'
import { ROOT, chrome } from '../browser.mjs'
import { person } from './person.mjs'

const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.wasm': 'application/wasm', '.css': 'text/css', '.json': 'application/json',
  '.svg': 'image/svg+xml', '.png': 'image/png', '.jpg': 'image/jpeg', '.woff2': 'font/woff2', '.webmanifest': 'application/manifest+json' }

/** A server on this computer. `/saved` takes a document, `/file/NAME` gives a file that `add` named, and the rest is the editor in `folder`. */
export async function startServer(folder) {
  const files = new Map()
  const waiting = []
  const server = http.createServer((request, answer) => {
    const name = decodeURIComponent(new URL(request.url, 'http://x').pathname)
    if (name === '/saved') {
      const parts = []
      request.on('data', (part) => parts.push(part)).on('end', () => { answer.writeHead(204).end(); waiting.shift()?.(new Uint8Array(Buffer.concat(parts))) })
      return
    }
    const file = name.startsWith('/file/') ? files.get(name.slice(6)) : folder && path.join(folder, name.endsWith('/') ? `${name}index.html` : name)
    if (!file || !fs.existsSync(file)) return answer.writeHead(404).end()
    answer.writeHead(200, { 'content-type': TYPES[path.extname(file)] ?? 'application/octet-stream', 'access-control-allow-origin': '*' }).end(fs.readFileSync(file))
  })
  await new Promise((ready) => server.listen(0, '127.0.0.1', ready))
  const origin = `http://127.0.0.1:${server.address().port}`
  return { origin, next: () => new Promise((done) => waiting.push(done)), add: (name, file) => { files.set(name, file); return `${origin}/file/${name}` }, close: () => server.close() }
}

/** Starts Chrome without a window. On a Mac it paints with the graphics processor, as it does for a person. */
export function startChrome() {
  const puppeteer = createRequire(path.join(ROOT, 'rhwp-studio/package.json'))('puppeteer-core')
  const graphics = process.platform === 'darwin' ? ['--enable-gpu', '--use-angle=metal', '--ignore-gpu-blocklist'] : []
  return puppeteer.launch({ executablePath: chrome(), headless: true, pipe: true, protocolTimeout: 600000,
    args: ['--no-sandbox', '--no-first-run', '--enable-precise-memory-info', '--window-size=1440,900', ...graphics] })
}

/** A new page with the editor at this address, and a person in front of it. */
export async function openEditor(browser, server, { url = `${server.origin}/`, scale = 2, pace, settings } = {}) {
  const context = await browser.createBrowserContext()
  const page = await context.newPage()
  await page.setViewport({ width: 1440, height: 900, deviceScaleFactor: scale })
  await page.emulateMediaFeatures([{ name: 'prefers-color-scheme', value: 'light' }])
  const errors = []
  page.on('pageerror', (error) => errors.push(String(error).slice(0, 200)))
  if (settings) await page.evaluateOnNewDocument((settings) => { try { localStorage.setItem('rhwp-settings', JSON.stringify(settings)) } catch {} }, settings)
  const me = await person(page, { server, pace })
  await me.start(url)
  return { me, page, errors, close: () => context.close() }
}
