// One of the browsers that work at the same time. It is a process of its own, so its checks do not slow the keys of another one.
// measure/cases/work.mjs starts it, and sends it one part after the other.
import fs from 'node:fs'
import path from 'node:path'
import { play } from './play.mjs'
import { PARTS } from './scenes.mjs'
import { openEditor, startChrome, startServer } from './stage.mjs'

const [folder, shots] = process.argv.slice(2)
const server = await startServer(path.join(folder, '../rhwp-studio/dist'))
const browser = await startChrome()
process.on('exit', () => browser.process()?.kill('SIGKILL'))

process.on('message', async ({ name, size, rate }) => {
  const part = PARTS.find((one) => one.name === name)
  const begin = performance.now()
  const editor = await openEditor(browser, server, { settings: part.settings })
  const result = await play(part, {
    me: editor.me, folder, size, rate,
    shots: shots && (async (what, page) => fs.writeFileSync(path.join(shots, `${what.replace(/\W+/g, '-')}-${rate}x.png`), await page.screenshot())),
  })
  result.problems.push(...editor.errors.map((error) => `The page has an error: ${error}`))
  await editor.close()
  const worked = performance.now()
  await result.check()
  const { steps, pause, facts, problems, cannot } = result
  process.send({ name, rate, steps, pause, facts, problems, cannot, seconds: [worked - begin, performance.now() - worked].map((ms) => Math.round(ms / 100) / 10) })
})
process.on('disconnect', () => process.exit(0))
process.send('ready')
