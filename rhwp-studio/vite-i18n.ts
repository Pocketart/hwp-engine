import { basename, join } from 'node:path';
import { readdirSync, statSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import type { Plugin } from 'vite';

const directory = join(import.meta.dirname, 'src', 'i18n', 'locales');
/** The folder of the catalogs in the build. The service worker stores only English before the first use. */
const FOLDER = 'assets/texts';

type Catalog = Record<string, string>;

/** The language of a module with a catalog, or null. */
function localeOf(id: string | null | undefined): string | null {
  return /\/src\/i18n\/locales\/([\w-]+)\.ts$/.exec((id ?? '').split('?')[0].replaceAll('\\', '/'))?.[1] ?? null;
}

async function catalog(locale: string): Promise<Catalog> {
  const file = join(directory, `${locale}.ts`);
  return (await import(`${pathToFileURL(file)}?changed=${statSync(file).mtimeMs}`)).default;
}

const escaped = (text: string) =>
  text.replaceAll('&', '&amp;').replaceAll('"', '&quot;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');

/** Puts the texts of a catalog into the elements of a page that have a `data-i18n*` attribute. */
export function fillPage(html: string, texts: Catalog): string {
  return html.replace(/<[a-z][^<>]*\sdata-i18n[^<>]*>[^<]*/g, (element) => {
    let result = element;
    for (const [, name, key] of element.matchAll(/\sdata-i18n-([a-z-]+)="([^"]+)"/g)) {
      if (texts[key] !== undefined) {
        result = result.replace(new RegExp(`(\\s${name}=)"[^"]*"`), (_, start) => `${start}"${escaped(texts[key])}"`);
      }
    }
    const text = texts[/\sdata-i18n="([^"]+)"/.exec(element)?.[1] ?? ''];
    return text === undefined ? result : result.replace(/>\s*[^\s<][^<]*$/, () => `>${escaped(text)}`);
  });
}

/**
 * Prepares the texts of the interface:
 * - A catalog gets the English text for each text that it does not have. The editor then loads only one catalog.
 * - A catalog writes itself into `globalThis.rhwpTexts`, so that the program finds it without waiting.
 * - The page shows the Korean texts of the catalog before the program starts.
 * - `locale-init.js` gets the names of the files, and loads the catalog of the user before the program.
 */
export function i18nPlugin(): Plugin {
  let base = '/';
  return {
    name: 'interface-texts',
    enforce: 'pre',
    configResolved(config) {
      base = config.base;
    },
    async transform(_code, id) {
      const locale = localeOf(id);
      if (!locale) return null;
      this.addWatchFile(join(directory, 'en.ts'));
      const texts = { ...await catalog('en'), ...await catalog(locale) };
      return {
        code: `const texts = ${JSON.stringify(texts)};
(globalThis.rhwpTexts ??= {})[${JSON.stringify(locale)}] = texts;
export default texts;`,
        map: null,
      };
    },
    transformIndexHtml: {
      order: 'post',
      async handler(html, { bundle }) {
        const chunks = Object.values(bundle ?? {}).flatMap((file) =>
          file.type === 'chunk' && localeOf(file.facadeModuleId) ? [[localeOf(file.facadeModuleId), base + file.fileName]] : []);
        const files = bundle ? chunks
          : readdirSync(directory).map((name) => [name.replace(/\.ts$/, ''), `${base}src/i18n/locales/${name}`]);
        const names = escaped(JSON.stringify(Object.fromEntries(files)));
        return fillPage(html, await catalog('ko'))
          .replace(/<script src="[^"]*locale-init\.js"/, (tag) => `${tag} data-catalogs="${names}"`);
      },
    },
  };
}

/** The name of the file of a chunk in the build. */
export function chunkFileNames(chunk: { facadeModuleId?: string | null }): string {
  const locale = localeOf(chunk.facadeModuleId);
  return locale ? `${FOLDER}/${basename(locale)}-[hash].js` : 'assets/[name]-[hash].js';
}

/** The catalogs that the service worker does not store before the first use, and the rule that stores them at the use. */
export const catalogsToIgnore = [`${FOLDER}/!(en-*).js`];
export const catalogsAtUse = {
  urlPattern: /\/assets\/texts\/[^/]+\.js$/,
  handler: 'CacheFirst' as const,
  options: { cacheName: 'texts-cache', expiration: { maxEntries: 6 } },
};
