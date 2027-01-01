import assert from 'node:assert/strict';
import test from 'node:test';
import { FirstEditPreparation, type EditPlace } from '../src/engine/first-edit-preparation.ts';

function fixture(steps = 2) {
  const asked: string[] = [];
  const waiting: (() => void)[] = [];
  let left = steps;
  let place: EditPlace | null = { section: 0, inObject: false };
  const preparation = new FirstEditPreparation(
    ({ section, inObject }) => { asked.push(`${section} ${inObject}`); return --left > 0; },
    () => place,
    work => waiting.push(work),
  );
  return {
    preparation, asked, waiting,
    move: (next: EditPlace | null) => { place = next; left = steps; preparation.caretMoved(); },
  };
}

test('the work before the first edit is done in steps, each in its own idle time', (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const { asked, waiting, move } = fixture();
  move({ section: 1, inObject: true });
  assert.equal(waiting.length, 0, 'the click itself does no work');
  t.mock.timers.tick(1000);
  assert.deepEqual(asked, []);
  waiting.shift()!();
  assert.deepEqual(asked, ['1 true']);
  waiting.shift()!();
  assert.deepEqual(asked, ['1 true', '1 true']);
  assert.equal(waiting.length, 0);
});

test('a caret that moves in the same text asks nothing again, and new pages ask again', (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const { preparation, asked, waiting, move } = fixture(1);
  const settle = () => { t.mock.timers.tick(1000); while (waiting.length) waiting.shift()!(); };
  move({ section: 0, inObject: false });
  settle();
  for (let letter = 0; letter < 5; letter++) move({ section: 0, inObject: false });
  settle();
  assert.deepEqual(asked, ['0 false']);
  move({ section: 0, inObject: true });
  settle();
  preparation.pagesChanged();
  preparation.pagesChanged();
  settle();
  assert.deepEqual(asked, ['0 false', '0 true', '0 true']);
});

test('a closed document gets no work', (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const { preparation, asked, waiting, move } = fixture();
  move({ section: 0, inObject: false });
  t.mock.timers.tick(1000);
  move(null);
  waiting.shift()!();
  move({ section: 0, inObject: false });
  t.mock.timers.tick(1000);
  preparation.dispose();
  waiting.shift()!();
  assert.deepEqual(asked, []);
});
