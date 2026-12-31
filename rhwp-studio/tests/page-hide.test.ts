import test from 'node:test';
import assert from 'node:assert/strict';
import { PAGE_HIDE_KEYS, pageHideOf, toggledPageHide } from '../src/core/page-hide.ts';

test('The last control of a page decides what the page hides', () => {
  const hide = pageHideOf([{ hideHeader: true }, { hideHeader: false, hidePageNum: true }]);
  assert.deepEqual(PAGE_HIDE_KEYS.filter((key) => hide[key]), ['hidePageNum']);
});

test('The switch hides all named parts, and shows them only if all are hidden', () => {
  const none = pageHideOf([]);
  const one = toggledPageHide(none, ['hideHeader']);
  const both = toggledPageHide(one, ['hideHeader', 'hideFooter']);
  assert.equal(both.hideHeader && both.hideFooter, true);
  assert.deepEqual(toggledPageHide(both, ['hideHeader', 'hideFooter']), none);
});
