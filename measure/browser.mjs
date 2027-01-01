// Runs a round of a case in Node.js or in Chromium. A local server gives the browser the cases, the packages and the documents.
import fs from 'node:fs'
import http from 'node:http'
import path from 'node:path'
import { createRequire } from 'node:module'
import { fileURLToPath, pathToFileURL } from 'node:url'

export const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..')

/** Like the browser, but in Node.js. The number makes a new instance of the package, with its own memory. */
let instances = 0
export const programIn = (folder) => ({ url: `${pathToFileURL(path.join(folder, 'rhwp.js'))}?${instances++}`, wasm: fs.readFileSync(path.join(folder, 'rhwp_bg.wasm')) })

export function chrome() {
  const known = [process.env.CHROME, '/usr/bin/chromium', '/usr/bin/google-chrome', '/usr/bin/chromium-browser',
    '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome']
  const found = known.find((one) => one && fs.existsSync(one))
  if (!found) throw new Error('Set CHROME to the program of Chromium or Chrome.')
  return found
}

/** Starts the browser. `run(name, folder, file, more)` does one round of a case in a new page. */
export async function startBrowser() {
  const puppeteer = createRequire(path.join(ROOT, 'rhwp-studio/package.json'))('puppeteer-core')
  const types = { '.js': 'text/javascript', '.mjs': 'text/javascript', '.wasm': 'application/wasm' }
  const folders = []
  const server = http.createServer((request, answer) => {
    const [, kind, ...rest] = decodeURIComponent(new URL(request.url, 'http://x').pathname).split('/')
    if (!kind) return answer.writeHead(200, { 'content-type': 'text/html' }).end('<!doctype html><title>measure</title>')
    const file = kind === 'package' ? path.join(folders[rest[0]], path.basename(rest[1])) : path.join(ROOT, kind, ...rest)
    if (!fs.existsSync(file)) return answer.writeHead(404).end()
    answer.writeHead(200, { 'content-type': types[path.extname(file)] ?? 'application/octet-stream' }).end(fs.readFileSync(file))
  })
  await new Promise((ready) => server.listen(0, '127.0.0.1', ready))
  const origin = `http://127.0.0.1:${server.address().port}`
  const browser = await puppeteer.launch({ executablePath: chrome(), headless: true, args: ['--no-sandbox'], protocolTimeout: 3600000 })
  return {
    async run(name, folder, file, more) {
      if (!folders.includes(folder)) folders.push(folder)
      const page = await browser.newPage()
      await page.goto(origin)
      const result = await page.evaluate(async (name, url, file, more) => {
        const { round } = await import(`/measure/cases/${name}.mjs`)
        const bytes = new Uint8Array(await (await fetch(`/${file}`)).arrayBuffer())
        return round({ url, bytes, ...more })
      }, name, `/package/${folders.indexOf(folder)}/rhwp.js`, file, more)
      await page.close()
      return result
    },
    async close() { await browser.close(); server.close() },
  }
}
