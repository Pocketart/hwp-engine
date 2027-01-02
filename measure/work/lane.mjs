// A browser with one part of the work. It is a process of its own, so the check of a part does not slow the keys of another one.
// measure/cases/work.mjs starts it, sends it the part, and tells it when to check the result.
import fs from 'node:fs'
import path from 'node:path'
import { play } from './play.mjs'
import { PARTS } from './scenes.mjs'
import { openEditor, startChrome, startServer } from './stage.mjs'

const [folder, shots] = process.argv.slice(2)
const server = await startServer(path.join(folder, '../rhwp-studio/dist'))
const browser = await startChrome()
process.on('exit', () => browser.process()?.kill('SIGKILL'))

process.once('message', async ({ name, size, rate }) => {
  const next = new Promise((ready) => process.once('message', ready))
  const part = PARTS.find((one) => one.name === name)
  const begin = performance.now()
  const editor = await openEditor(browser, server, { settings: part.settings })
  const result = await play(part, {
    me: editor.me, folder, size, rate,
    shots: shots && (async (what, page) => fs.writeFileSync(path.join(shots, `${what.replace(/\W+/g, '-')}-${rate}x.png`), await page.screenshot())),
  })
  result.problems.push(...editor.errors.map((error) => `The page has an error: ${error}`))
  await editor.close()
  await browser.close()
  const worked = performance.now()
  process.send('worked')
  await next
  const from = performance.now()
  await result.check()
  const { steps, pause, facts, problems, cannot } = result
  process.send({ name, rate, steps, pause, facts, problems, cannot, seconds: [worked - begin, performance.now() - from].map((ms) => Math.round(ms / 100) / 10) })
})
process.on('disconnect', () => process.exit(0))
process.send('ready')
