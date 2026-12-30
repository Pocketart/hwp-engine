import { existsSync, readdirSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';

/** The path of Chrome on this computer. CHROME_PATH selects another one. */
export function resolveChromePath() {
  const envPath = process.env.CHROME_PATH || process.env.PUPPETEER_EXECUTABLE_PATH;
  if (envPath && existsSync(envPath)) return envPath;

  const systemChrome = [
    '/usr/bin/google-chrome-stable',
    '/usr/bin/google-chrome',
    '/usr/bin/chromium-browser',
    '/usr/bin/chromium',
    '/snap/bin/chromium',
    '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  ].find((candidate) => existsSync(candidate));
  if (systemChrome) return systemChrome;

  const cacheRoot = path.join(os.homedir(), '.cache', 'puppeteer');
  if (!existsSync(cacheRoot)) return envPath || '';

  const stack = [cacheRoot];
  const candidates = [];
  while (stack.length) {
    const current = stack.pop();
    let entries;
    try {
      entries = readdirSync(current, { withFileTypes: true });
    } catch {
      continue;
    }
    for (const entry of entries) {
      const candidate = path.join(current, entry.name);
      if (entry.isDirectory()) {
        stack.push(candidate);
      } else if (entry.isFile() && (entry.name === 'chrome' || entry.name === 'chrome-headless-shell')) {
        candidates.push(candidate);
      }
    }
  }

  const entries = candidates.sort().reverse();
  return entries.find((candidate) => path.basename(candidate) === 'chrome') || entries[0] || envPath || '';
}
