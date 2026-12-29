#!/usr/bin/env node
// Draws the brand of rocket-hwp: the rocket, the name, the picture of the first page and all icons.
//
//   (cd rhwp-studio && npm ci)      # once, for puppeteer-core
//   CHROME=/usr/bin/chromium node brand/build.mjs
//
// Everything is drawn here as lines and curves, so no font is necessary. brand/README.md says what each file is for.
import fs from 'node:fs'
import { createRequire } from 'node:module'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const here = path.dirname(fileURLToPath(import.meta.url))
const studio = path.join(here, '../rhwp-studio/public')
export const COLORS = { night: '#0B1030', dusk: '#2A1B5E', fire: '#FF3B2F', orange: '#FF7A1A', sun: '#FFD23F', paper: '#FFFFFF', shade: '#CBD5EE', navy: '#1B3A6B', egg: '#D2691E' }
const C = COLORS

/** The same random numbers each time, so the files only change when the drawing changes. */
let seed = 7
const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647
const between = (low, high) => +(low + random() * (high - low)).toFixed(1)

const gradients = `
  <linearGradient id="fire" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${C.sun}"/><stop offset=".45" stop-color="${C.orange}"/><stop offset="1" stop-color="${C.fire}"/></linearGradient>
  <linearGradient id="tail" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${C.orange}"/><stop offset=".5" stop-color="${C.fire}" stop-opacity=".75"/><stop offset="1" stop-color="${C.fire}" stop-opacity="0"/></linearGradient>
  <linearGradient id="sky" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${C.night}"/><stop offset="1" stop-color="${C.dusk}"/></linearGradient>`

/** The rocket, with its nose up, 300 high without the fire. Its window is the letter ㅎ, the first letter of 한글. */
const BODY = 'M0-170C62-118 88-52 88 14C88 62 74 100 52 130H-52C-74 100-88 62-88 14C-88-52-62-118 0-170Z'
const rocket = `
  <path d="M-70 28C-128 58-146 112-138 176C-112 146-84 130-50 128Z" fill="${C.fire}"/>
  <path d="M70 28C128 58 146 112 138 176C112 146 84 130 50 128Z" fill="${C.orange}"/>
  <path d="${BODY}" fill="${C.paper}"/>
  <path d="M0-170C62-118 88-52 88 14C88 62 74 100 52 130H0Z" fill="${C.shade}"/>
  <path d="M-40 130H40L30 150H-30Z" fill="${C.navy}"/>
  <g stroke="${C.night}" stroke-width="19" stroke-linecap="round" fill="none"><path d="M0-94V-80M-46-44H46"/><circle cy="34" r="37"/></g>`
const flame = (long = 1) => `
  <g class="flame"><path d="M-34 154C-60 ${200 * long} -22 ${236 * long} 0 ${290 * long}C22 ${236 * long} 60 ${200 * long} 34 154Z" fill="url(#fire)"/><path d="M-17 154C-28 ${184 * long} -10 ${200 * long} 0 ${228 * long}C10 ${200 * long} 28 ${184 * long} 17 154Z" fill="#FFF3C4"/></g>`

/** The letters of the name, as lines in a box of 100 with the base line at 100. */
const LETTERS = {
  r: [62, 'M0 100V0M0 52C0 20 22 0 56 2'],
  o: [104, 'M52 0A50 50 0 1 1 51.9 0'],
  c: [92, 'M88 18A50 50 0 1 0 88 82'],
  k: [84, 'M0 100V-46M74 0L6 60M30 42L78 100'],
  e: [102, 'M3 50H99A48 50 0 1 0 84 86'],
  t: [66, 'M26-34V68C26 92 40 102 62 98M0 2H60'],
  h: [90, 'M0 100V-46M0 50C0 18 20 0 44 0C70 0 86 16 86 48V100'],
  w: [126, 'M0 0L31 98L62 14L93 98L124 0'],
  p: [104, 'M0 0V146M0 50A50 50 0 1 1 0 50.1'],
  '-': [60, 'M4 54H52'],
  // The Korean name has the same height as a letter with a stem, from -46 to 100. The circle of 한 is the window of the rocket.
  로: [124, 'M16-42H108V-9H16V25H110M62 34V84M2 84H122'],
  켓: [122, 'M4-42H60C60-4 40 24 6 38M8-8H54M72-6H92M92-42V40M118-46V46M62 50C60 74 42 92 12 100M62 58C70 80 88 94 114 100'],
  한: [124, 'M44-46V-42M8-24H80M44-8A22 22 0 1 1 43.9-8M104-46V48M104 2H124M20 64V100H112'],
  글: [122, 'M16-46H108C108-34 107-27 105-20M2 8H120M16 38H106V68H16V98H110'],
}
function word(text, paint, weight = 23, gap = 32) {
  let x = 0
  const parts = []
  for (const letter of text) {
    const [width, d] = LETTERS[letter]
    parts.push(`<path transform="translate(${x})" d="${d}"/>`)
    x += width + gap
  }
  return { width: x - gap, svg: `<g fill="none" stroke="${paint}" stroke-width="${weight}" stroke-linecap="round" stroke-linejoin="round">${parts.join('')}</g>` }
}
const HEAT = [C.sun, C.orange, C.fire]
/** The colors of a logo on a light page. The yellow of the fire is hard to read there. */
const LIGHT = [C.night, ['#F2600C', C.fire, '#C4124A']]
const NAMES = { en: ['rocket', '-hwp', 23, 32, 30], ko: ['로켓', '한글', 18, 26, 34] }
/** The complete name, which leans to the right as if it moves. `ink` is the color of the first word, `heat` of the second. */
function name(ink, heat = HEAT, language = 'en') {
  const [one, two, weight, gap, between] = NAMES[language]
  const id = `word-${language}`
  const first = word(one, ink, weight, gap)
  const second = word(two, heat ? `url(#${id})` : ink, weight, gap)
  const paint = heat ? `<linearGradient id="${id}" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="${second.width}" y2="0">${heat.map((color, i) => `<stop offset="${i / 2}" stop-color="${color}"/>`).join('')}</linearGradient>` : ''
  const flat = (svg) => svg.replace(/<path transform="translate\((\d+)\)" d="([^"]+)"\/>/g, (_, x, d) => `<path d="${move(d, +x)}"/>`)
  return { width: first.width + between + second.width, defs: paint, svg: `<g transform="skewX(-9)">${first.svg}<g transform="translate(${first.width + between})">${flat(second.svg)}</g></g>` }
}
/** Moves a path to the right, so one color can go over several letters. */
function move(d, x) {
  return d.replace(/([MLCAHV])([^MLCAHV]*)/g, (_, kind, rest) => {
    const n = (rest.match(/-?\d*\.?\d+/g) ?? []).map(Number)
    if (kind === 'V') return `V${n[0]}`
    if (kind === 'H') return `H${n[0] + x}`
    if (kind === 'A') return `A${n.slice(0, 5).join(' ')} ${n[5] + x} ${n[6]}`
    return kind + n.map((value, i) => (i % 2 ? value : value + x)).join(' ')
  })
}

const svg = (width, height, body, more = '') =>
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${width} ${height}" width="${width}" height="${height}" role="img" aria-label="rocket-hwp"><defs>${gradients}${more}</defs>${body}</svg>\n`

const TILT = 'rotate(38)'
/** What each drawing really covers, in its own units: left, top, right, bottom. Measured in the painted picture. */
const BOUNDS = { ship: [-217, -134, 111, 229], en: [-28, -58, 1177, 158], ko: [-21, -55, 584, 109] }
const wide = (kind) => BOUNDS[kind][2] - BOUNDS[kind][0]
const high = (kind) => BOUNDS[kind][3] - BOUNDS[kind][1]
/** Puts the middle of a drawing on a point. */
function put(kind, x, y, scale, drawing) {
  const [left, top, right, bottom] = BOUNDS[kind]
  return `<g transform="translate(${+(x - ((left + right) / 2) * scale).toFixed(2)} ${+(y - ((top + bottom) / 2) * scale).toFixed(2)}) scale(${+scale.toFixed(4)})">${drawing}</g>`
}
const tilted = (drawing) => `<g transform="${TILT}">${drawing}</g>`
/** The icon of an app: the rocket on the night sky. `round` is the radius of the corners, `size` the part of the height that it fills. */
const icon = (round, size) => svg(512, 512, `<rect width="512" height="512" rx="${round}" fill="url(#sky)"/>
  <g fill="${C.paper}"><circle cx="92" cy="120" r="7"/><circle cx="168" cy="64" r="4"/><circle cx="426" cy="330" r="6"/><circle cx="360" cy="446" r="4"/><circle cx="70" cy="250" r="4"/></g>
  ${put('ship', 256, 256, (512 * size) / high('ship'), tilted(flame() + rocket))}`)

/** The rocket in one color, for a stamp, an engraving or a print without colors. The ㅎ is a hole in the body. */
const mono = (ink) => `<g fill="${ink}"><path d="M-98 36C-134 66-146 112-138 176C-116 150-92 139-62 134C-81 104-95 72-98 36ZM98 36C134 66 146 112 138 176C116 150 92 139 62 134C81 104 95 72 98 36ZM-34 146C-60 192-22 228 0 290C22 228 60 192 34 146Z"/>
  <path fill-rule="evenodd" d="${BODY}M-9.5-94A9.5 9.5 0 0 1 9.5-94V-80A9.5 9.5 0 0 1-9.5-80ZM-46-53.5H46A9.5 9.5 0 0 1 46-34.5H-46A9.5 9.5 0 0 1-46-53.5ZM-46.5 34A46.5 46.5 0 1 1 46.5 34A46.5 46.5 0 1 1-46.5 34ZM-27.5 34A27.5 27.5 0 1 1 27.5 34A27.5 27.5 0 1 1-27.5 34Z"/></g>`
const ship = (ink) => (ink ? mono(ink) : flame() + rocket)
const markOf = (ink) => svg(512, 512, put('ship', 256, 256, 480 / high('ship'), tilted(ship(ink))))

/** The rocket with the name beside it, both on one middle line. `plate` puts the night sky behind it, `one` draws all of
 * it in one color. */
function logo(ink, heat, { plate = false, language = 'en', one = false } = {}) {
  const text = name(ink, one ? null : heat, language)
  const edge = plate ? 40 : 8
  const tall = 196
  const height = tall + 2 * edge
  const first = tall / high('ship')
  // The letters with a stem are as high as the rocket. The Korean letters have no such stems, so they are a little lower.
  const second = (language === 'en' ? 1 : 0.84) * tall / high(language)
  const gap = 34
  const width = Math.round(2 * edge + wide('ship') * first + gap + wide(language) * second)
  return svg(width, height, `${plate ? `<rect width="${width}" height="${height}" rx="40" fill="url(#sky)"/>` : ''}${put('ship', edge + (wide('ship') * first) / 2, height / 2, first, tilted(ship(one && ink)))}${put(language, width - edge - (wide(language) * second) / 2, height / 2, second, text.svg)}`, text.defs)
}
/** The rocket above both names, all on one line from top to bottom. */
function stacked(ink, heat) {
  const en = name(ink, heat)
  const ko = name(ink, heat, 'ko')
  return svg(620, 560, `${put('ship', 310, 158, 300 / high('ship'), tilted(ship()))}${put('en', 310, 386, 600 / wide('en'), en.svg)}${put('ko', 310, 512, 270 / wide('ko'), ko.svg)}`, en.defs + ko.defs)
}

/** A page of a document that flies in the tail of the rocket. */
const page = (x, y, turn, size, lines) => `<g transform="translate(${x} ${y}) rotate(${turn}) scale(${size})"><g class="page"><path d="M-42-58H22L42-38V58H-42Z" fill="${C.paper}"/><path d="M22-58V-38H42Z" fill="${C.shade}"/>${lines}</g></g>`
const TEXT = `<g stroke="${C.navy}" stroke-width="6" stroke-linecap="round" opacity=".55"><path d="M-28-34H6M-28-16H28M-28 2H28M-28 20H28M-28 38H10"/></g>`
const TABLE = `<g fill="none" stroke="${C.navy}" stroke-width="4" opacity=".65"><path d="M-28-34H6M-28-14H28V40H-28ZM-28 4H28M-28 22H28M-9-14V40M10-14V40"/></g><path d="M-26-12H26V2H-26Z" fill="${C.orange}" opacity=".5"/>`

/** The egg of the logo of rhwp, open: the rocket came out of it. */
const egg = `<g><path d="M-92 0L-66-26L-44 2L-18-30L0-4V96C-54 96-92 58-92 0Z" fill="${C.navy}"/><path d="M92 0L70-28L46 0L22-26L0-4V96C54 96 92 58 92 0Z" fill="${C.egg}"/><path d="M-92 0L-66-26L-44 2L-18-30L0-4L22-26L46 0L70-28L92 0" fill="none" stroke="${C.paper}" stroke-opacity=".5" stroke-width="4" stroke-linejoin="round"/></g>`

const MOTION = `<style>
  .flame{animation:burn .22s ease-in-out infinite alternate;transform-origin:0 150px}
  .star{animation:shine 3.4s ease-in-out infinite alternate}
  .ship{animation:float 5s ease-in-out infinite alternate}
  .page{animation:turn 6s ease-in-out infinite alternate}
  .line{animation:pass 1.6s linear infinite}
  @keyframes burn{to{transform:scale(.93,1.13)}}
  @keyframes shine{from{opacity:.25}to{opacity:1}}
  @keyframes float{from{transform:translate(-6px,7px)}to{transform:translate(7px,-8px)}}
  @keyframes turn{from{transform:rotate(-7deg)}to{transform:rotate(8deg) translateY(-7px)}}
  @keyframes pass{from{stroke-dashoffset:0}to{stroke-dashoffset:-260}}
  @media(prefers-reduced-motion:reduce){.flame,.star,.ship,.page,.line{animation:none}}
</style>`

function scene(width, height, { ship, words, planet, moving }) {
  seed = 7
  const stars = Array.from({ length: Math.round(width / 11) }, () => `<circle class="star" cx="${between(0, width)}" cy="${between(0, height * 0.86)}" r="${between(0.8, 2.8)}" style="animation-delay:-${between(0, 6)}s"/>`).join('')
  const text = name(C.paper)
  const korean = name(C.paper, HEAT, 'ko')
  const scale = words.width / wide('en')
  const body = `${moving ? MOTION : ''}<rect width="${width}" height="${height}" fill="url(#sky)"/>
  <circle cx="${ship.x}" cy="${ship.y}" r="${height * 0.62}" fill="url(#glow)"/>
  <g fill="${C.paper}">${stars}</g>
  <circle cx="${width * planet.x}" cy="${height + planet.r - planet.h}" r="${planet.r + 26}" fill="${C.orange}" opacity=".12"/>
  <circle cx="${width * planet.x}" cy="${height + planet.r - planet.h}" r="${planet.r}" fill="url(#ground)"/>
  <g transform="translate(${ship.x} ${ship.y}) rotate(${ship.turn}) scale(${ship.size})"><path d="M-30 170C-84 330-60 560-14 ${ship.tail}H14C60 560 84 330 30 170Z" fill="url(#tail)" opacity=".6"/>
    <g class="line" stroke="${C.sun}" stroke-width="5" stroke-linecap="round" stroke-dasharray="70 190" opacity=".7"><path d="M-116 200V${ship.tail - 20}"/><path d="M116 170V${ship.tail - 60}" stroke-dashoffset="90"/><path d="M-58 330V${ship.tail}" stroke-dashoffset="150"/><path d="M64 300V${ship.tail - 20}" stroke-dashoffset="30"/></g></g>
  <g transform="translate(${planet.egg[0]} ${planet.egg[1]}) rotate(-8) scale(${planet.egg[2]})">${egg}</g>
  ${ship.pages.map(([x, y, turn, size], i) => page(x, y, turn, size, i % 2 ? TABLE : TEXT)).join('')}
  <g transform="translate(${ship.x} ${ship.y})"><g class="ship"><g transform="rotate(${ship.turn}) scale(${ship.size})">${flame(1.15)}${rocket}</g></g></g>
  ${put('en', words.x + words.width / 2, words.y, scale, text.svg)}
  ${put('ko', words.x + (wide('ko') * scale) / 4, words.y + 178 * scale, scale / 2, korean.svg)}`
  const more = `${text.defs}${korean.defs}<radialGradient id="glow"><stop offset="0" stop-color="${C.orange}" stop-opacity=".34"/><stop offset="1" stop-color="${C.orange}" stop-opacity="0"/></radialGradient><linearGradient id="ground" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#4B2F8F"/><stop offset=".12" stop-color="${C.night}"/></linearGradient>`
  return svg(width, height, body, more)
}
const hero = (moving) => scene(1280, 420, {
  moving,
  ship: { x: 1010, y: 138, turn: 38, size: 0.74, tail: 430, pages: [[846, 112, -18, 0.62], [944, 318, 14, 0.66], [748, 236, 24, 0.5]] },
  words: { x: 72, y: 174, width: 600 },
  planet: { x: 0.64, r: 1500, h: 58, egg: [812, 352, 0.66] },
})
const social = scene(1280, 640, {
  ship: { x: 930, y: 204, turn: 38, size: 1.02, tail: 450, pages: [[708, 138, -18, 0.86], [838, 470, 14, 0.9], [1130, 500, -12, 0.6]] },
  words: { x: 60, y: 262, width: 570 },
  planet: { x: 0.51, r: 1500, h: 84, egg: [640, 545, 0.95] },
})

/** The name without the rocket. */
function wordmark(ink, heat, language = 'en') {
  const text = name(ink, heat, language)
  return svg(wide(language) + 16, high(language) + 16, put(language, wide(language) / 2 + 8, high(language) / 2 + 8, 1, text.svg), text.defs)
}

const files = {
  'mark.svg': markOf(),
  'mark-mono-dark.svg': markOf(C.paper),
  'mark-mono-light.svg': markOf(C.night),
  'icon.svg': icon(112, 0.8),
  'icon-square.svg': icon(0, 0.68),
  'icon-small.svg': icon(96, 0.9),
  'logo-dark.svg': logo(C.paper, HEAT),
  'logo-light.svg': logo(...LIGHT),
  'logo-plate.svg': logo(C.paper, HEAT, { plate: true }),
  'logo-mono-dark.svg': logo(C.paper, null, { one: true }),
  'logo-mono-light.svg': logo(C.night, null, { one: true }),
  'logo-ko-dark.svg': logo(C.paper, HEAT, { language: 'ko' }),
  'logo-ko-light.svg': logo(...LIGHT, { language: 'ko' }),
  'logo-ko-plate.svg': logo(C.paper, HEAT, { language: 'ko', plate: true }),
  'logo-ko-mono-dark.svg': logo(C.paper, null, { language: 'ko', one: true }),
  'logo-ko-mono-light.svg': logo(C.night, null, { language: 'ko', one: true }),
  'stacked-dark.svg': stacked(C.paper, HEAT),
  'stacked-light.svg': stacked(...LIGHT),
  'word-dark.svg': wordmark(C.paper, HEAT),
  'word-light.svg': wordmark(...LIGHT),
  'word-ko-dark.svg': wordmark(C.paper, HEAT, 'ko'),
  'word-ko-light.svg': wordmark(...LIGHT, 'ko'),
  'hero.svg': hero(true),
  'hero-still.svg': hero(false),
  'social.svg': social,
}
const write = (file, text) => fs.writeFileSync(file, text.replace(/\n\s+/g, '\n'))
for (const [file, text] of Object.entries(files)) write(path.join(here, file), text)
write(path.join(studio, 'images/rocket-hwp.svg'), files['logo-plate.svg'])
write(path.join(studio, 'icons/icon.svg'), files['icon-small.svg'])

const chrome = [process.env.CHROME, '/usr/bin/chromium', '/usr/bin/google-chrome', '/usr/bin/chromium-browser'].find((file) => file && fs.existsSync(file))
if (!chrome) {
  console.error('The SVG files are ready. Set CHROME to the program of Chromium or Chrome for the PNG files.')
  process.exit(1)
}
const puppeteer = createRequire(path.join(here, '../rhwp-studio/package.json'))('puppeteer-core')
const browser = await puppeteer.launch({ executablePath: chrome, args: ['--no-sandbox'] })
const tab = await browser.newPage()
/** Paints a drawing as PNG. */
async function paint(drawing, width, height, out) {
  await tab.setViewport({ width: 1280, height: 800 })
  await tab.setContent(`<!doctype html><style>*{margin:0;padding:0}svg{display:block;width:${width}px;height:${height}px}</style>${drawing}`)
  const picture = Buffer.from(await tab.screenshot({ clip: { x: 0, y: 0, width, height }, omitBackground: true }))
  if (out) fs.writeFileSync(out, picture)
  return picture
}
await paint(social, 1280, 640, path.join(here, 'social.png'))
for (const size of [128, 192, 256, 512]) await paint(files[size === 512 ? 'icon-square.svg' : 'icon.svg'], size, size, path.join(studio, `icons/icon-${size}.png`))

// favicon.ico holds PNG files of three sizes.
const sizes = [16, 32, 48]
const pictures = []
for (const size of sizes) pictures.push(await paint(files['icon-small.svg'], size, size))
const head = Buffer.alloc(6 + 16 * sizes.length)
head.writeUInt16LE(1, 2)
head.writeUInt16LE(sizes.length, 4)
let offset = head.length
pictures.forEach((picture, i) => {
  head.writeUInt8(sizes[i], 6 + 16 * i)
  head.writeUInt8(sizes[i], 7 + 16 * i)
  head.writeUInt16LE(1, 10 + 16 * i)
  head.writeUInt16LE(32, 12 + 16 * i)
  head.writeUInt32LE(picture.length, 14 + 16 * i)
  head.writeUInt32LE(offset, 18 + 16 * i)
  offset += picture.length
})
fs.writeFileSync(path.join(studio, 'favicon.ico'), Buffer.concat([head, ...pictures]))
await browser.close()
console.log('brand and rhwp-studio/public are ready.')
