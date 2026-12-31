/**
 * Checks and completes the texts of the interface.
 *
 *   npm run texts                 the missing and the faulty texts of each language
 *   node texts.mjs ja             the missing texts of a language, as JSON with the English texts
 *   node texts.mjs ja new.json    adds the translated texts of a JSON file to the language, and removes the texts that
 *                                 English does not have now
 *
 * The English catalog decides the keys and their order. English shows where a language has no text.
 */
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const directory = join(import.meta.dirname, 'src', 'i18n', 'locales');
const KOREAN = /[\u1100-\u11ff\u3130-\u318f\uac00-\ud7a3]/g;

/** The languages with a catalog, English first. */
export const languages = readdirSync(directory).map((name) => name.replace(/\.ts$/, ''))
  .sort((a, b) => (b === 'en') - (a === 'en') || a.localeCompare(b));

export async function readCatalog(language) {
  return (await import(pathToFileURL(join(directory, `${language}.ts`)))).default;
}

/** The space around a text. The program joins some texts, for example `Level: ` and a number. */
const space = (text) => text.replace(/\S[^]*\S|\S/, '|');
const placeholders = (text) => (text.match(/\{\w+\}/g) ?? []).sort().join(' ');

/** The keys without a text in a language. */
export const missingKeys = (english, texts) => Object.keys(english).filter((key) => texts[key] === undefined);

/** What is wrong in the catalog of a language, one line for each fault. A missing text is not a fault. */
export function faultsOf(language, english, texts) {
  const faults = [];
  for (const [key, text] of Object.entries(texts)) {
    const original = english[key];
    if (original === undefined) faults.push(`${key}: the English catalog does not have this key`);
    else if (!text.trim()) faults.push(`${key}: the text is empty`);
    else if (placeholders(text) !== placeholders(original)) faults.push(`${key}: "${text}" does not have the placeholders of "${original}"`);
    else if (language !== 'ko' && space(text) !== space(original)) faults.push(`${key}: "${text}" has another space at its start or end than "${original}"`);
    else if (language !== 'ko' && (text.match(KOREAN) ?? []).some((letter) => !original.includes(letter))) {
      faults.push(`${key}: "${text}" has Korean letters`);
    }
  }
  return faults;
}

/** Writes a catalog in the order of the English one. A key that English does not have goes away. */
function writeCatalog(language, english, texts) {
  const lines = Object.keys(english).filter((key) => texts[key] !== undefined)
    .map((key) => `  ${JSON.stringify(key)}: ${JSON.stringify(texts[key])},`);
  writeFileSync(join(directory, `${language}.ts`),
    `/** The texts of the interface. \`npm run texts\` checks them, and docs/BUILDING.md tells how to add one. */\nexport default {\n${lines.join('\n')}\n};\n`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [language, file] = process.argv.slice(2);
  const english = await readCatalog('en');
  if (file) {
    const known = Object.entries(await readCatalog(language)).filter(([key]) => english[key] !== undefined);
    const texts = { ...Object.fromEntries(known), ...JSON.parse(readFileSync(file, 'utf8')) };
    const faults = faultsOf(language, english, texts);
    if (faults.length) throw new Error(`Nothing changed.\n${faults.join('\n')}`);
    writeCatalog(language, english, texts);
  } else if (language) {
    const missing = missingKeys(english, await readCatalog(language));
    console.log(JSON.stringify(Object.fromEntries(missing.map((key) => [key, english[key]])), null, 2));
  } else {
    for (const name of languages) {
      const texts = await readCatalog(name);
      const faults = faultsOf(name, english, texts);
      console.log(`${name.padEnd(6)} ${missingKeys(english, texts).length} missing, ${faults.length} faulty`);
      for (const fault of faults) console.log(`  ${fault}`);
    }
  }
}
