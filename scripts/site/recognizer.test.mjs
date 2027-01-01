// Runs the recognizer of the website on the recorded strokes of Gesto, like gesto-core does.
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import path from 'node:path';
import test from 'node:test';

const source = readFileSync(new URL('../../docs/site.js', import.meta.url), 'utf8');
const code = source.split('// recognizer:start')[1].split('// recognizer:end')[0];
const createRecognizer = new Function(`${code}; return createRecognizer;`)();
const letters = { up: 'U', down: 'D', left: 'L', right: 'R' };

function recognize(points) {
  const recognizer = createRecognizer();
  for (const [x, y] of points) recognizer.append(x, y);
  return recognizer.directions();
}

test('the recorded strokes give the same directions as in Gesto', () => {
  const reference = process.env.GESTO_REFERENCE_DIR;
  assert.ok(reference, 'GESTO_REFERENCE_DIR is not set');
  const folder = path.join(reference, 'GestoCore/Tests/GestoCoreTests/Fixtures');
  const files = readdirSync(folder).filter((name) => name.endsWith('.json'));
  assert.ok(files.length >= 10);
  for (const name of files) {
    const { points, expected } = JSON.parse(readFileSync(path.join(folder, name), 'utf8'));
    const wanted = expected.map((direction) => letters[direction]).join('');
    assert.equal(recognize(points.map(({ x, y }) => [x, y])), wanted, name);
  }
});

test('a click is no gesture', () => {
  assert.equal(recognize([[10, 10], [14, 12]]), '');
});

test('eight directions are kept', () => {
  const points = [[0, 0]];
  for (let i = 0; i < 8; i += 1) {
    const [x, y] = points.at(-1);
    points.push(i % 2 === 0 ? [x + 40, y] : [x, y + 40]);
  }
  assert.equal(recognize(points), 'RDRDRDRD');
});

test('a ninth direction discards the stroke', () => {
  const points = [[0, 0]];
  for (let i = 0; i < 9; i += 1) {
    const [x, y] = points.at(-1);
    points.push(i % 2 === 0 ? [x + 40, y] : [x, y + 40]);
  }
  assert.equal(recognize(points), '');
});
