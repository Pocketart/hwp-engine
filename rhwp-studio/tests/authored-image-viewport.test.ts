// 합성 transport 계약: 실물 문서의 시각 검증을 대신하지 않는다.
import test from 'node:test';
import assert from 'node:assert/strict';
import { visibleFlowImageBbox, flowImageOpsFromNarrowQuery } from '../src/view/flow-image-clip.ts';

const owner = { x: 0, y: 0, width: 100, height: 50 };
const painted = { x: 200, y: 100, width: 100, height: 50 };
const clip = { x: 225, y: 110, width: 50, height: 30 };
const path: [number, number][] = [[225,110],[275,110],[275,140],[225,140]];

test('A picture that its page moves and cuts keeps its own place', () => {
  const images = flowImageOpsFromNarrowQuery(JSON.stringify({cacheable:true,images:[{
    bbox:owner,paintBbox:painted,clip,paintClipPath:path,mime:'image/png',sourceImageKey:'source',
  }]}),()=>'blob:test');
  assert.ok(images);
  assert.deepEqual(images[0].bbox,owner);
  assert.deepEqual(images[0].clip,clip);
  assert.deepEqual(images[0].paintClipPath,path);
  assert.deepEqual(visibleFlowImageBbox(images[0]),clip);
});
