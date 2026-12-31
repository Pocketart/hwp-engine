/**
 * Runs browser tests with one server, several at the same time, in Chrome without a window.
 *
 *   npm run e2e                     all tests
 *   npm run e2e -- undo table       only tests with one of these texts in their file name
 *   npm run e2e -- --workers 4      so many at the same time
 *
 * Without --workers, the processors and the memory of the computer decide how many tests run at the same time. The tests
 * that were the longest in the last run start first. output/e2e/times.json has the times.
 *
 * It needs the package in pkg/. The output of each test is in output/e2e/logs. The list e2e/known-failures.txt has the
 * tests that failed before. The command runs each other failed test again, alone, because a busy computer can cause a
 * failure. It fails if the test fails again.
 */
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { resolveChromePath } from './chrome-path.mjs';
import { hideTestFonts, showTestFonts } from './test-fonts.mjs';
import { startViteDevServer, studioRoot } from './vite-server.mjs';

const here = path.dirname(fileURLToPath(import.meta.url));
const logs = path.resolve(studioRoot, '../output/e2e/logs');
const args = process.argv.slice(2);
const at = args.indexOf('--workers');
/** The memory that one test needs with its Chrome. All tests together use half of the computer's memory at most. */
const MEMORY = 1.2 * 2 ** 30;
const memory = Math.min(os.totalmem(), process.constrainedMemory() || Infinity); // a container can have less
const fitting = Math.max(1, Math.min(os.availableParallelism(), Math.floor(memory / 2 / MEMORY)));
const workers = at < 0 ? fitting : Number(args.splice(at, 2)[1]);
const LIMIT = 180_000;
const names = fs.readdirSync(here).filter((f) => f.endsWith('.test.mjs')).map((f) => f.slice(0, -'.test.mjs'.length))
  .filter((name) => args.length === 0 || args.some((part) => name.includes(part))).sort();
if (names.length === 0) throw new Error('No test has one of these texts in its name');
const list = path.join(here, 'known-failures.txt');
const known = new Set(fs.existsSync(list) ? fs.readFileSync(list, 'utf8').split('\n').map((l) => l.split('#')[0].trim()).filter(Boolean) : []);

fs.mkdirSync(logs, { recursive: true });
const timesFile = path.join(logs, '../times.json');
const times = fs.existsSync(timesFile) ? JSON.parse(fs.readFileSync(timesFile, 'utf8')) : {};
const chrome = resolveChromePath();
const server = await startViteDevServer({ quiet: true });
showTestFonts();
process.once('exit', hideTestFonts);
for (const signal of ['SIGINT', 'SIGTERM']) process.once(signal, () => process.exit(1));
const run = (name) => new Promise((done) => {
  const start = Date.now();
  const log = fs.openSync(path.join(logs, `${name}.log`), 'w');
  const child = spawn(process.execPath, [`e2e/${name}.test.mjs`, '--mode=headless'],
    { cwd: studioRoot, stdio: ['ignore', log, log], env: { ...process.env, VITE_URL: server.url, CHROME_PATH: chrome, CHROMIUM_PATH: chrome } });
  const timer = setTimeout(() => child.kill('SIGKILL'), LIMIT);
  child.once('exit', (code) => {
    clearTimeout(timer);
    fs.closeSync(log);
    done({ name, ok: code === 0, seconds: (Date.now() - start) / 1000 });
  });
});
const results = [];
const start = Date.now();
/** A test without a time is new. It starts first, because it can be long. */
const seconds = (name) => times[name] ?? Infinity;
const queue = [...names].sort((a, b) => (seconds(a) === seconds(b) ? 0 : seconds(b) - seconds(a)));
await Promise.all(Array.from({ length: Math.min(workers, queue.length) }, async () => {
  for (let name = queue.shift(); name; name = queue.shift()) {
    const result = await run(name);
    results.push(result);
    if (result.ok || known.has(name)) times[name] = Math.round(result.seconds * 10) / 10;
  }
}));
for (const result of results.filter((r) => !r.ok && !known.has(r.name))) {
  result.ok = (await run(result.name)).ok;
  console.log(`${result.ok ? 'passes alone:' : 'FAILED'} ${result.name}, output/e2e/logs/${result.name}.log`);
}
await server.stop();
fs.writeFileSync(timesFile, `${JSON.stringify(times, null, 1)}\n`);
const failed = results.filter((r) => !r.ok && !known.has(r.name)).map((r) => r.name).sort();
const repaired = results.filter((r) => r.ok && known.has(r.name)).map((r) => r.name).sort();
console.log(`${results.length} tests, ${results.filter((r) => r.ok).length} pass, ${failed.length} fail, ${results.filter((r) => !r.ok && known.has(r.name)).length} known, ${Math.round((Date.now() - start) / 1000)} seconds with ${workers} at the same time`);
if (failed.length) console.log(`Failed: ${failed.join(' ')}`);
if (repaired.length) console.log(`These passed. If they always pass, remove them from e2e/known-failures.txt: ${repaired.join(' ')}`);
process.exit(failed.length ? 1 : 0);
