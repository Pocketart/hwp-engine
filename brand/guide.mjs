#!/usr/bin/env node
// Writes the CI guide, brand/CI-GUIDE.pdf, from the SVG files of brand/build.mjs.
//
//   CHROME=/usr/bin/chromium node brand/guide.mjs
//
// Ghostscript turns all letters into curves, so the PDF contains no font. The text needs a Korean font on the computer.
import { execFileSync } from 'node:child_process'
import fs from 'node:fs'
import { createRequire } from 'node:module'
import os from 'node:os'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const here = path.dirname(fileURLToPath(import.meta.url))
const image = (file, style = "") => {
  const drawing = fs.readFileSync(path.join(here, `${file}.svg`), "utf8")
  // A picture that the page stretches on purpose needs a drawing that allows it.
  const text = style.includes("object-fit:fill") ? drawing.replace("<svg ", "<svg preserveAspectRatio=\"none\" ") : drawing
  return `<img src="data:image/svg+xml;base64,${Buffer.from(text).toString("base64")}" style="${style}">`
}

const rgb = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16))
function cmyk(hex) {
  const [r, g, b] = rgb(hex).map((v) => v / 255)
  const k = 1 - Math.max(r, g, b)
  return [r, g, b].map((v) => (k === 1 ? 0 : (1 - v - k) / (1 - k))).concat(k).map((v) => Math.round(v * 100)).join(' / ')
}
const light = (hex) => {
  const [r, g, b] = rgb(hex).map((v) => v / 255).map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4))
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}
const contrast = (a, b) => {
  const [x, y] = [light(a), light(b)].sort((m, n) => n - m)
  return ((x + 0.05) / (y + 0.05)).toFixed(1)
}

const pages = []
let part = ''
const page = (korean, english, body) => pages.push(`<section><header><b>${korean}</b><span>${english}</span><i>${part}</i></header>${body}<footer>${image('word-light', 'height:22px')}<span>CI Guide 1.0</span><span>${pages.length + 1}</span></footer></section>`)
const box = (inside, style = '', note = '') => `<figure><div class="box" style="${style}">${inside}</div>${note && `<figcaption>${note}</figcaption>`}</figure>`
const NIGHT = 'background:linear-gradient(#0B1030,#2A1B5E)'
const both = (korean, english) => `<p class="ko">${korean}</p><p class="en">${english}</p>`

pages.push(`<section class="cover">${image('hero-still', 'position:absolute;left:0;top:0;width:1600px;height:525px;object-fit:cover')}<div><h1>CI Guide</h1><h2>로켓한글 브랜드 가이드라인</h2><p>rocket-hwp &nbsp; Version 1.0 &nbsp; 2026.12</p></div></section>`)

part = '1 기본 시스템 Basic system'
page('브랜드 이야기', 'The idea', `<div class="two"><div>${both('로켓한글은 알에서 태어났습니다. 두 가지 색의 알은 원작 rhwp의 상징입니다. 그 알에서 나온 로켓이 한글 문서를 싣고 날아갑니다.', 'rocket-hwp comes out of an egg. The egg in two colors is the symbol of rhwp, the original. The rocket that leaves it carries documents.')}${both('로켓의 창은 한글의 첫 글자 ㅎ입니다.', 'The window of the rocket is the letter ㅎ, the first letter of 한글.')}<table><tr><th>빠르게</th><td>Fast. Show it with numbers.</td></tr><tr><th>정확하게</th><td>Correct. A page looks the same as in Hancom's program.</td></tr><tr><th>정직하게</th><td>Honest. Say it when a result is not better.</td></tr></table></div>${box(image('social', 'width:100%'), 'padding:0;overflow:hidden')}</div><div class="row story">${[['mark', '로켓 Rocket', '빠름 Speed'], ['mark-mono-light', 'ㅎ', '한글의 첫 글자 The first letter of 한글'], ['word-ko-light', '로켓한글', '국문 이름 Korean name']].map(([file, title, note]) => `<div>${box(image(file, 'max-height:140px;max-width:72%'), 'height:176px')}<b>${title}</b><small>${note}</small></div>`).join('')}</div>`)

const grid = `<svg viewBox="0 0 512 512" style="position:absolute;inset:0;width:100%;height:100%">${Array.from({ length: 17 }, (_, i) => `<path d="M${i * 32} 0V512M0 ${i * 32}H512" stroke="#5B6BB0" stroke-width=".8" opacity="${i % 4 ? 0.35 : 0.9}"/>`).join('')}<g transform="translate(326.1 193.2) scale(1.3223) rotate(38)" fill="none" stroke="#FF3B2F" stroke-width="1.2" stroke-dasharray="5 4"><path d="M0-230V310"/><path d="M-150 34H150"/><circle cy="34" r="46.5"/><circle cy="34" r="88"/></g></svg>`
page('심볼마크', 'Symbol', `<div class="two"><div>${box(`<div style="position:relative;width:520px;height:520px">${image('mark', 'width:520px;height:520px')}${grid}</div>`, 'height:600px')}</div><div>${both('심볼마크는 로켓한글을 대표하는 가장 중요한 요소입니다. 항상 제공된 원본 파일을 사용하고, 다시 그리지 않습니다.', 'The symbol is the most important part of the brand. Always use the original file. Do not draw it again.')}<table><tr><th>기울기 Angle</th><td>38° to the right</td></tr><tr><th>격자 Grid</th><td>16 × 16 units</td></tr><tr><th>창 Window</th><td>ㅎ: a short line, a bar and a circle</td></tr><tr><th>몸체 Body</th><td>Left half Paper, right half Shade</td></tr></table><div class="row">${box(image('mark-mono-light', 'height:150px'), 'width:200px;height:190px', '단색 One color')}${box(image('mark-mono-dark', 'height:150px'), `width:200px;height:190px;${NIGHT}`, '반전 Reversed')}</div></div></div>`)

page('로고타입', 'Logotype', `<div class="two">${box(image('word-light', 'width:88%'), 'height:300px', '영문 English: rocket-hwp')}${box(image('word-ko-light', 'width:76%'), 'height:300px', '국문 Korean: 로켓한글')}</div><div class="two" style="margin-top:26px"><div>${both('두 로고타입은 끝이 둥근 선으로 그렸고, 앞으로 9° 기울었습니다. 한 이름 안에서 선의 굵기는 같습니다. 뒤 단어에만 불꽃 색을 씁니다.', 'Both names are drawn with round lines and lean forward by 9°. All lines of a name have the same weight. Only the second word has the colors of the fire.')}</div><div><table><tr><th>영문 표기</th><td>rocket-hwp. Small letters, with the hyphen</td></tr><tr><th>국문 표기</th><td>로켓한글. 붙여 씁니다 (one word)</td></tr><tr><th>틀린 표기</th><td><s>Rocket HWP</s> &nbsp; <s>RocketHWP</s> &nbsp; <s>로켓 한글</s> &nbsp; <s>로케트한글</s></td></tr></table></div></div>`)

page('시그니처', 'Signatures', `<div class="grid3">${box(image('logo-light', 'width:92%'), 'height:220px', '가로형 영문 Horizontal, English')}${box(image('logo-ko-light', 'width:80%'), 'height:220px', '가로형 국문 Horizontal, Korean')}${box(image('stacked-light', 'height:200px'), 'height:220px', '세로형 국영문 Vertical, both names')}${box(image('logo-dark', 'width:92%'), `height:220px;${NIGHT}`, '어두운 바탕 On dark')}${box(image('logo-ko-dark', 'width:80%'), `height:220px;${NIGHT}`, '어두운 바탕 On dark')}${box(image('stacked-dark', 'height:200px'), `height:220px;${NIGHT}`, '어두운 바탕 On dark')}</div>${both('시그니처는 심볼마크와 로고타입의 정해진 조합입니다. 크기, 간격, 위치를 바꾸지 않습니다. 가로형을 먼저 쓰고, 폭이 좁을 때만 세로형을 씁니다.', 'A signature is a fixed combination of symbol and name. Do not change sizes, distances or places. Use the horizontal one first, and the vertical one only if the place is narrow.')}`)

const clear = `<div style="position:relative;padding:43px;border:2px dashed #FF3B2F">${image('logo-light', 'width:560px;display:block;outline:1px solid #5B6BB0')}${['left:0;top:0', 'right:0;top:0', 'left:0;bottom:0', 'right:0;bottom:0'].map((at) => `<b style="position:absolute;${at};width:43px;height:43px;background:#FF7A1A33;color:#C2410C;display:grid;place-items:center">X</b>`).join('')}</div>`
page('여백과 최소 크기', 'Clear space and smallest size', `<div class="two">${box(clear, 'height:360px', 'X = 로켓 창(ㅎ의 동그라미) 지름의 2배 &nbsp; X = twice the diameter of the window')}<div>${both('시그니처 둘레에 X만큼 비워 둡니다. 이 안에 글자, 그림, 선을 넣지 않습니다.', 'Keep the distance X free on all sides. Put no text, picture or line there.')}<table><tr><th></th><th>화면 Screen</th><th>인쇄 Print</th></tr><tr><th>가로형 Horizontal</th><td>120 px wide</td><td>30 mm wide</td></tr><tr><th>세로형 Vertical</th><td>96 px wide</td><td>24 mm wide</td></tr><tr><th>심볼마크 Symbol</th><td>24 px</td><td>7 mm</td></tr><tr><th>앱 아이콘 App icon</th><td>16 px, icon-small</td><td></td></tr></table></div></div><div class="row" style="align-items:end;margin-top:20px">${[[560, 'logo-light'], [240, 'logo-light'], [120, 'logo-light'], [96, 'stacked-light'], [24, 'mark'], [16, 'icon-small']].map(([width, file]) => `<figure>${image(file, `width:${width}px`)}<figcaption>${width} px</figcaption></figure>`).join('')}</div>`)

const colors = [['Night', '밤', '#0B1030', '바탕, 글자 Background, text'], ['Dusk', '노을', '#2A1B5E', '바탕의 아래쪽 Lower part of the sky'], ['Fire', '불꽃', '#FF3B2F', '주 색상 Main color'], ['Orange', '주황', '#FF7A1A', '주 색상 Main color'], ['Sun', '해', '#FFD23F', '강조, 어두운 바탕만 Accent, on dark only'], ['Paper', '종이', '#FFFFFF', '바탕, 몸체 Background, body'], ['Shade', '그늘', '#CBD5EE', '몸체의 그늘 Shade of the body'], ['Ember', '잉걸불', '#C2410C', '화면 단추, 링크 Buttons, links']]
page('전용 색상', 'Colors', `<div class="colors">${colors.map(([en, ko, hex, use]) => `<div><div style="background:${hex}"></div><b>${ko} ${en}</b><code>${hex}<br>RGB ${rgb(hex).join(' / ')}<br>CMYK ${cmyk(hex)}</code><small>${use}</small></div>`).join('')}</div><div class="two" style="margin-top:18px"><div><div style="height:46px;border-radius:8px;background:linear-gradient(90deg,#FFD23F,#FF7A1A,#FF3B2F)"></div><figcaption>불꽃 그라데이션, 어두운 바탕 Fire, on dark</figcaption><div style="height:46px;margin-top:10px;border-radius:8px;background:linear-gradient(90deg,#F2600C,#FF3B2F,#C4124A)"></div><figcaption>불꽃 그라데이션, 밝은 바탕 Fire, on light</figcaption></div><div>${both(`작은 글자는 대비 4.5 이상을 지킵니다. 흰 바탕의 Ember는 ${contrast('#C2410C', '#FFFFFF')}, Night는 ${contrast('#0B1030', '#FFFFFF')}입니다. Sun, Orange, Fire는 흰 바탕의 작은 글자에 쓰지 않습니다.`, `Small text needs a contrast of 4.5 or more. On white, Ember has ${contrast('#C2410C', '#FFFFFF')} and Night has ${contrast('#0B1030', '#FFFFFF')}. Do not use Sun, Orange or Fire for small text on white.`)}<p class="en">CMYK 값은 계산값입니다. 인쇄 전에 교정쇄를 확인합니다. The CMYK values are calculated. Check a proof before you print.</p></div></div>`)

const photo = 'background:repeating-linear-gradient(45deg,#7a8b5c 0 18px,#c9a227 18px 36px,#8c4a3a 36px 54px)'
page('바탕 활용', 'Backgrounds', `<div class="grid3">${box(image('logo-light', 'width:86%'), 'height:200px', '흰색 White: logo-light')}${box(image('logo-light', 'width:86%'), 'height:200px;background:#F0F2F8', '밝은 색 Light: logo-light')}${box(image('logo-dark', 'width:86%'), `height:200px;${NIGHT}`, '밤하늘 Night: logo-dark')}${box(image('logo-dark', 'width:86%'), 'height:200px;background:#1b1f27', '어두운 색 Dark: logo-dark')}${box(image('logo-mono-light', 'width:86%'), 'height:200px;background:#FF7A1A', '강한 색 Strong color: logo-mono')}${box(image('logo-plate', 'width:80%'), `height:200px;${photo}`, '사진, 무늬 Photo or pattern: logo-plate')}</div>${both('바탕의 밝기에 맞는 파일을 고릅니다. 파일 이름의 light와 dark는 바탕의 밝기입니다. 확실하지 않으면 logo-plate를 씁니다.', 'Choose the file for the background. In a file name, light and dark mean the page behind the logo. If you are not sure, use logo-plate.')}`)

const wrong = (inside, ko, en, style = '') => box(`${inside}<em>✕</em>`, `height:220px;position:relative;overflow:hidden;${style}`, `${ko}<br>${en}`)
page('사용 금지', 'Do not', `<div class="grid4">${wrong(image('logo-light', 'width:88%;height:120px;object-fit:fill'), '비율을 바꾸지 않습니다', 'Do not stretch it')}${wrong(image('logo-light', 'width:88%;transform:rotate(-14deg)'), '돌리지 않습니다', 'Do not turn it')}${wrong(image('logo-light', 'width:88%;filter:hue-rotate(140deg)'), '색을 바꾸지 않습니다', 'Do not change the colors')}${wrong(image('logo-light', 'width:88%;filter:drop-shadow(8px 10px 5px #0008)'), '그림자를 넣지 않습니다', 'Do not add effects')}${wrong(image('logo-dark', 'width:88%'), '밝은 바탕에 dark 파일을 쓰지 않습니다', 'No dark file on a light page')}${wrong(image('logo-light', 'width:88%'), '복잡한 바탕에 바로 놓지 않습니다', 'Not directly on a pattern', photo)}${wrong(`<div style="display:flex;align-items:center;flex-direction:row-reverse">${image('mark', 'height:62px')}${image('word-light', 'height:40px')}</div>`, '배열을 바꾸지 않습니다', 'Do not change the order')}${wrong(`${image('mark', 'height:90px')}<span style="font:italic 700 34px serif">Rocket HWP</span>`, '다른 글꼴로 쓰지 않습니다', 'Do not set the name in a font')}</div>`)

part = '2 응용 시스템 Applications'
page('앱 아이콘', 'App icons', `<div class="row" style="align-items:end;gap:44px">${[['icon', 330, '기본 Standard'], ['icon-square', 330, '모서리 없음 Square, for systems that cut the corners'], ['icon-small', 128, '작은 크기 Small'], ['icon-small', 48, '48 px'], ['icon-small', 32, '32 px'], ['icon-small', 16, '16 px']].map(([file, size, note]) => `<figure style="max-width:330px">${image(file, `width:${size}px`)}<figcaption>${note}</figcaption></figure>`).join('')}</div><div style="margin-top:34px">${both('아이콘의 로켓은 항상 가운데에 있습니다. 48 px 이하에서는 로켓이 더 큰 icon-small을 씁니다. 안드로이드처럼 모서리를 자르는 곳에는 icon-square를 씁니다. 아이콘 위에 글자나 배지를 넣지 않습니다.', 'The rocket is always in the middle of the icon. For 48 px or less, use icon-small, which has a larger rocket. For systems that cut the corners, such as Android, use icon-square. Put no text or badge on the icon.')}</div>`)

const card = (inside, style) => `<div style="width:338px;height:188px;border-radius:10px;box-shadow:0 6px 24px #0b103033;position:relative;overflow:hidden;${style}">${inside}</div>`
page('적용 예', 'Examples', `<div class="two"><div class="row" style="gap:16px">${card(`${image('logo-dark', 'position:absolute;left:34px;top:66px;width:270px')}`, NIGHT)}${card(`${image('logo-ko-light', 'position:absolute;left:24px;top:20px;width:150px')}<p style="position:absolute;left:30px;bottom:18px;margin:0;font-size:15px;line-height:1.5"><b>이름 Name</b><br>name@example.com</p>`, 'background:#fff')}<figcaption>명함 Name card, 90 × 50 mm</figcaption></div><div><div style="border-radius:10px;overflow:hidden;box-shadow:0 6px 24px #0b103033"><div style="background:#dfe3ec;padding:9px 14px;display:flex;gap:9px;align-items:center;font-size:15px">${image('icon-small', 'width:20px')}보고서.hwp - rocket-hwp</div><div style="background:#1B2456;height:14px"></div><div style="height:140px;display:grid;place-items:center">${image('logo-plate', 'width:330px')}</div></div><figcaption>편집기 창 Window of the editor</figcaption></div></div><div class="row" style="margin-top:26px;align-items:center">${image('social', 'width:560px;border-radius:10px')}<div style="width:200px;height:200px;border-radius:50%;background:#0B1030;display:grid;place-items:center">${image('mark-mono-dark', 'width:140px')}</div><div style="width:200px;height:200px;border-radius:14px;background:#FF7A1A;display:grid;place-items:center">${image('mark-mono-light', 'width:140px')}</div><div style="max-width:330px">${both('링크 미리보기에는 social.png, 단색 스티커와 각인에는 mark-mono를 씁니다.', 'Use social.png for the preview of a link, and mark-mono for stickers and engravings in one color.')}</div></div>`)

page('글과 이름', 'Text and name', `<div class="two text"><div>${both('본문 글꼴은 Pretendard 또는 Noto Sans KR입니다. 둘 다 무료이며 SIL Open Font License를 따릅니다. 로고타입은 글꼴이 아니므로 본문에 쓰지 않습니다.', 'Text uses Pretendard or Noto Sans KR. Both are free under the SIL Open Font License. The logotype is not a font. Do not write other words in its style.')}<table><tr><th>제목 Heading</th><td style="font-weight:700;font-size:30px">빠르고 정확한 한글 문서</td></tr><tr><th>본문 Text</th><td>문서를 열고, 고치고, 저장합니다. Open, change and save documents.</td></tr></table></div><div>${both('문장에서는 보통 글자로 rocket-hwp 또는 로켓한글이라고 씁니다. 한 글에서 처음 나올 때는 “로켓한글(rocket-hwp)”로 함께 씁니다.', 'In a sentence, write rocket-hwp or 로켓한글 in normal letters. The first time in a Korean text, write both: “로켓한글(rocket-hwp)”.')}${both('원작을 말할 때는 rhwp를 밝힙니다. 한컴과 관계가 있는 것처럼 쓰지 않습니다. 한컴의 로고, 색, 서체를 함께 쓰지 않습니다.', 'Name rhwp as the original. Never write as if there is a connection with Hancom. Do not use the logo, colors or fonts of Hancom beside ours.')}</div></div>`)

part = '3 파일 Files'
const FILES = {
  '로고와 이름': ['Logos and names', ['logo-light', 'logo-dark', 'logo-plate', 'logo-ko-light', 'logo-ko-dark', 'logo-ko-plate', 'logo-mono-light', 'logo-mono-dark', 'word-light', 'word-dark', 'logo-ko-mono-light', 'logo-ko-mono-dark', 'word-ko-light', 'word-ko-dark']],
  '심볼, 아이콘, 그림': ['Symbols, icons and pictures', ['mark', 'mark-mono-light', 'mark-mono-dark', 'icon', 'icon-square', 'icon-small', 'stacked-light', 'stacked-dark', 'hero', 'hero-still', 'social']],
}
const drawings = fs.readdirSync(here).filter((file) => file.endsWith('.svg'))
const shown = Object.values(FILES).flatMap(([, files]) => files)
const missing = drawings.map((file) => file.slice(0, -4)).filter((file) => !shown.includes(file))
if (missing.length) throw new Error(`Add these drawings to FILES: ${missing.join(', ')}`)
for (const [korean, [english, files]] of Object.entries(FILES))
  page(korean, english, `<div class="files">${files.map((file) => `<a href="https://github.com/Pocketart/rocket-hwp/blob/main/brand/${file}.svg"><span style="${file.endsWith('-dark') ? NIGHT : ''}">${image(file)}</span>${file}.svg</a>`).join('')}</div>${both('모든 그림은 SVG이며, 이 PDF 안에도 벡터로 들어 있습니다. 그림을 누르면 원본이 열립니다. 원본 SVG는 이 PDF에 첨부 파일로도 들어 있습니다.', 'All drawings are SVG, and they are vectors in this PDF too. Click a drawing to open its file. The SVG files are also attached to this PDF.')}`)

const STYLE = `@page{size:1600px 900px;margin:0}*{box-sizing:border-box}body{margin:0;font:18px/1.6 Pretendard,"Noto Sans KR","Noto Sans CJK KR",sans-serif;color:#0B1030}
section{width:1600px;height:900px;padding:56px 80px;position:relative;break-after:page;overflow:hidden}
header{display:flex;align-items:baseline;gap:18px;border-bottom:3px solid #0B1030;padding-bottom:14px;margin-bottom:30px}header b{font-size:38px;line-height:1.1}header span{font-size:24px;color:#C2410C}header i{margin-left:auto;font-style:normal;font-size:15px;color:#5B6480}
footer{position:absolute;left:80px;right:80px;bottom:24px;display:flex;align-items:center;gap:24px;font-size:14px;color:#5B6480}footer span:last-child{margin-left:auto}
.two{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1fr);gap:52px}.grid3{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:20px 26px;margin-bottom:22px}.grid4{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:44px 26px}.row{display:flex;flex-wrap:wrap;gap:30px}
figure{margin:0}.box{display:flex;align-items:center;justify-content:center;border:1px solid #D5DAE8;border-radius:10px;padding:16px}figcaption{font-size:15px;color:#5B6480;margin-top:7px;line-height:1.45}
.ko{margin:0 0 4px;font-size:20px;font-weight:500}.en{margin:0 0 20px;font-size:16px;color:#4A5270}
table{border-collapse:collapse;width:100%;margin-bottom:22px;font-size:17px}th,td{border-bottom:1px solid #D5DAE8;padding:9px 12px 9px 0;text-align:left;vertical-align:middle}th{font-weight:700}s{color:#B4232A}
.colors{display:grid;grid-template-columns:repeat(4,1fr);gap:18px 26px}.colors>div>div{height:104px;border-radius:10px;border:1px solid #D5DAE8;margin-bottom:8px}.colors code{display:block;font:14px/1.5 "DejaVu Sans Mono",monospace}.colors small{color:#5B6480;font-size:14px}
em{position:absolute;right:10px;top:4px;color:#D11A2A;font:700 34px/1 sans-serif}
.story{margin-top:34px;gap:26px;flex-wrap:nowrap}.story>div{flex:1}.story b{display:block;margin-top:8px}.story small{color:#5B6480;font-size:15px}
.text .ko{font-size:25px}.text .en{font-size:20px;margin-bottom:34px}.text td,.text th{font-size:21px;padding:14px 12px 14px 0}
.files{display:grid;grid-template-columns:repeat(5,minmax(0,1fr));gap:18px 20px;margin-bottom:24px}.files a{color:#4A5270;text-decoration:none;font-size:15px}.files span{display:flex;align-items:center;justify-content:center;height:150px;border:1px solid #D5DAE8;border-radius:10px;margin-bottom:5px}.files img{max-width:86%;max-height:122px}
.cover{padding:0;color:#fff;background:#2A1B5E}.cover div{position:absolute;left:104px;bottom:74px}.cover h1{font-size:84px;margin:0;line-height:1.1}.cover h2{font-size:34px;margin:10px 0 16px;font-weight:500}.cover p{margin:0;font-size:20px;color:#CBD5EE}`

const chrome = [process.env.CHROME, '/usr/bin/chromium', '/usr/bin/google-chrome', '/usr/bin/chromium-browser'].find((file) => file && fs.existsSync(file))
if (!chrome) throw new Error('Set CHROME to the program of Chromium or Chrome.')
const work = fs.mkdtempSync(path.join(os.tmpdir(), 'guide-'))
const browser = await createRequire(path.join(here, '../rhwp-studio/package.json'))('puppeteer-core').launch({ executablePath: chrome, args: ['--no-sandbox'] })
const tab = await browser.newPage()
await tab.setContent(`<!doctype html><html lang="ko"><title>rocket-hwp CI Guide</title><style>${STYLE}</style>${pages.join('')}</html>`)
await tab.pdf({ path: `${work}/guide.pdf`, preferCSSPageSize: true, printBackground: true })
await browser.close()
// Attach the drawings, so that a person who has only the PDF also has them.
const quoted = (text) => `(${text.replace(/[\\()]/g, '\\$&')})`
fs.writeFileSync(`${work}/attach.ps`, drawings.map((file, i) => {
  fs.copyFileSync(path.join(here, file), path.join(work, file))
  const name = quoted(file)
  return `[/_objdef {f${i}} /type /stream /OBJ pdfmark [{f${i}} << /Type /EmbeddedFile /Subtype (image/svg+xml) cvn >> /PUT pdfmark [{f${i}} ${quoted(path.join(work, file))} (r) file /PUT pdfmark [{f${i}} /CLOSE pdfmark [/Name ${name} /FS << /Type /Filespec /F ${name} /UF ${name} /EF << /F {f${i}} >> >> /EMBED pdfmark`
}).join('\n'))
execFileSync('gs', [`--permit-file-read=${work}/`, '-q', '-dNOPAUSE', '-dBATCH', '-dSAFER', '-sDEVICE=pdfwrite', '-dNoOutputFonts', '-dCompatibilityLevel=1.7', `-sOutputFile=${work}/curves.pdf`, `${work}/guide.pdf`, `${work}/attach.ps`])
// Some systems let Ghostscript write only into the folder for temporary files.
fs.copyFileSync(`${work}/curves.pdf`, path.join(here, 'CI-GUIDE.pdf'))
fs.rmSync(work, { recursive: true, force: true })
console.log(`brand/CI-GUIDE.pdf has ${pages.length} pages.`)
