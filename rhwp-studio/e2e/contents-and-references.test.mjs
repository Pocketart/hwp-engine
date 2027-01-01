/** The methods of the editor for the table of contents and the cross references, with a save in both formats. */
import { strict as assert } from 'node:assert';
import { runTest, createNewDocument } from './helpers.mjs';

await runTest('Table of contents and cross references', async ({ page }) => {
  for (const format of ['hwp', 'hwpx']) {
    await createNewDocument(page);
    const result = await page.evaluate(format => {
      const wasm = window.__wasm;
      const texts = () => {
        const count = wasm.getParagraphCount(0);
        return Array.from({ length: count }, (_, para) => wasm.getTextRange(0, para, 0, wasm.getParagraphLength(0, para)));
      };
      const heading = wasm.getStyleList().find(style => style.name === '개요 1').id;
      ['보기: ', '하나', '둘'].forEach((text, para) => {
        if (para > 0) wasm.splitParagraph(0, para - 1, wasm.getParagraphLength(0, para - 1));
        wasm.insertText(0, para, 0, text);
        if (para > 0) wasm.applyStyle(0, para, heading);
      });
      const [, second] = wasm.getReferenceTargets();
      const place = { section: 0, para: 0, cellPath: [] };
      const inserted = wasm.insertCrossReference({ place, offset: 4, atCaret: true, target: second, content: 'number', link: true });
      const made = wasm.createTableOfContents(0, 0, 0, { levels: 1 });
      const { doc } = wasm;
      wasm.loadDocument(format === 'hwp' ? doc.exportHwp() : doc.exportHwpx(), 'contents.' + format);
      const before = texts();
      wasm.splitParagraph(0, 5, 0);
      wasm.insertText(0, 5, 0, '새 장');
      const [contents] = wasm.getTablesOfContents();
      const updated = wasm.updateTableOfContents(contents.fieldId);
      const references = wasm.updateCrossReferences();
      const [reference] = wasm.getCrossReferences();
      const [link] = wasm.getHyperlinkContext({ section: 0, para: 1, cellPath: [] }).links;
      return {
        inserted, made, before, contents, updated, references, reference, after: texts(),
        found: wasm.getReferencePlace(link.uri), missing: wasm.getReferencePlace('?#999999'),
      };
    }, format);
    assert.equal(result.inserted.text, '2.');
    assert.deepEqual([result.made.ok, result.made.entries], [true, 2]);
    assert.deepEqual(result.before, ['<제목 차례>', '1. 하나\t1', '2. 둘\t1', '', '보기: 2.', '하나', '둘']);
    assert.equal(result.contents.canUpdate, true);
    assert.deepEqual(result.updated.added, ['1. 새 장']);
    assert.deepEqual([result.references.total, result.references.changed], [1, 1]);
    assert.deepEqual(result.after, ['<제목 차례>', '1. 새 장\t1', '2. 하나\t1', '3. 둘\t1', '', '보기: 3.', '새 장', '하나', '둘']);
    assert.deepEqual([result.reference.kind, result.reference.content, result.reference.link], ['heading', 'number', true]);
    // The first line of the table of contents is a link to the first heading.
    assert.deepEqual([result.found.place.para, result.found.control, result.missing], [6, null, null]);
  }
});
