import test from 'node:test';
import assert from 'node:assert/strict';
import { isSameRenderDocument, type RenderDocumentIdentity } from '../src/view/render-document-identity.ts';

const DOC_A: RenderDocumentIdentity = { digest: 'blake3:aaaa', generation: 1 };
const DOC_B: RenderDocumentIdentity = { digest: 'blake3:bbbb', generation: 2 };

test('Two documents are the same only with the same content and the same opening', () => {
  assert.equal(isSameRenderDocument(DOC_A, { ...DOC_A }), true);
  assert.equal(isSameRenderDocument(DOC_A, DOC_B), false);
  // The same file, opened again
  assert.equal(isSameRenderDocument(DOC_A, { digest: DOC_A.digest, generation: 2 }), false);
  // An unknown document is not equal to another unknown document.
  assert.equal(isSameRenderDocument({ digest: null, generation: 1 }, { digest: null, generation: 1 }), false);
  assert.equal(isSameRenderDocument(null, DOC_A), false);
});
