import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const canvasView = readFileSync(
  new URL('../src/view/canvas-view.ts', import.meta.url),
  'utf8',
);
const ruler = readFileSync(new URL('../src/view/ruler.ts', import.meta.url), 'utf8');

test('문서 화면이 새로 서면 눈금자에게 알린다', () => {
  // 최초 쪽 정보를 다 세운 뒤에 알려야 눈금자가 빈 쪽을 읽지 않는다.
  const body = canvasView.match(
    /async loadPreparedDocument\(\): Promise<void> \{(?<body>[\s\S]*?)\n  \}\n/,
  )?.groups?.body;
  assert.ok(body, '최초 페이지 구성 본문을 찾지 못했다');
  assert.match(body, /document-view-loaded/);
  assert.ok(
    body.includes("this.updateVisiblePages('initial')") &&
      body.indexOf("this.updateVisiblePages('initial')") < body.indexOf('document-view-loaded'),
    '쪽 배치를 마친 뒤에 알려야 한다',
  );
});

test('the rulers draw again when a document is on the screen', () => {
  // The caret, the scroll position and the zoom can be the same as in the document before.
  // Without this event the rulers then stay empty. The ruler-resize tests check what is drawn.
  assert.match(ruler, /eventBus\.on\('document-view-loaded', \(\) => this\.drawAgain\(\)\)/);
});
