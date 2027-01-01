// The field on the page where visitors draw a gesture and see what Gesto would do.
// Everything stays in the page: nothing is sent and nothing is stored.
(() => {
  'use strict';

  const field = document.getElementById('field');
  const pad = document.getElementById('pad');
  const hint = document.getElementById('hint');
  const hud = document.getElementById('hud');
  const announcement = document.getElementById('announcement');
  const cards = [...document.querySelectorAll('[data-gesture]')];
  const context = pad.getContext('2d');
  if (!context) return;

  const ARROWS = { L: '←', R: '→', U: '↑', D: '↓' };
  // The list on the page is the only place that names the gestures.
  const gestures = cards.map((card) => ({
    keys: card.dataset.gesture,
    name: card.querySelector('b').textContent,
  }));

  // recognizer:start
  // Port of GestureRecognizer.swift from Gesto with its defaults: 20 pixels for a segment,
  // 10 degrees of tolerance around the diagonals, at most 8 directions. y grows downward.
  function createRecognizer() {
    const MINIMUM_LENGTH = 20;
    const RATIO = Math.tan((45 - 10) * Math.PI / 180);
    const MAXIMUM_DIRECTIONS = 8;
    let anchor = null;
    let directions = '';
    let overflowed = false;

    function classify(dx, dy) {
      const horizontal = dx >= 0 ? 'R' : 'L';
      const vertical = dy >= 0 ? 'D' : 'U';
      const last = directions.at(-1);
      if (Math.abs(dy) <= Math.abs(dx) * RATIO) return horizontal;
      if (Math.abs(dx) <= Math.abs(dy) * RATIO) return vertical;
      if (last === horizontal || last === vertical) return last;
      return Math.abs(dx) >= Math.abs(dy) ? horizontal : vertical;
    }

    return {
      append(x, y) {
        if (overflowed) return;
        if (!anchor) {
          anchor = [x, y];
          return;
        }
        const dx = x - anchor[0];
        const dy = y - anchor[1];
        if (dx * dx + dy * dy < MINIMUM_LENGTH * MINIMUM_LENGTH) return;
        const direction = classify(dx, dy);
        if (direction !== directions.at(-1)) {
          if (directions.length >= MAXIMUM_DIRECTIONS) {
            overflowed = true;
            directions = '';
            return;
          }
          directions += direction;
        }
        anchor = [x, y];
      },
      directions: () => directions,
      isOverflowed: () => overflowed,
    };
  }
  // recognizer:end

  const FADE_MILLISECONDS = 700;
  const HIGHLIGHT_MILLISECONDS = 1800;
  let points = [];
  let recognizer = null;
  let pointer = null;
  let frame = 0;
  let highlightTimer = 0;
  let isUsed = false;
  let width = 0;
  let height = 0;
  let shownDirections = null;

  function arrows(keys) {
    return [...keys].map((key) => ARROWS[key]).join(' ');
  }

  // Up, down, left, right, like the suggestions of the app.
  function order(keys) {
    return Number([...keys].map((key) => 'UDLR'.indexOf(key)).join(''));
  }

  function resize() {
    const ratio = Math.min(window.devicePixelRatio || 1, 2);
    width = pad.clientWidth;
    height = pad.clientHeight;
    pad.width = width * ratio;
    pad.height = height * ratio;
    context.setTransform(ratio, 0, 0, ratio, 0, 0);
    if (isUsed) paint(points, 1);
    else paint(example(), 0.75);
  }

  // Up, then left: shown until the visitor draws.
  function example() {
    const x = width / 2;
    const y = height / 2;
    const size = Math.min(y * 0.42, 90);
    return [[x + size, y + size * 0.45], [x + size, y - size * 0.5], [x - size, y - size * 0.5]];
  }

  function paint(line, opacity) {
    context.clearRect(0, 0, width, height);
    if (line.length < 2) return;
    context.globalAlpha = opacity;
    context.strokeStyle = '#5f96ff';
    context.fillStyle = '#5f96ff';
    context.shadowColor = '#5f96ff';
    context.shadowBlur = 18;
    context.lineWidth = 6;
    context.lineCap = 'round';
    context.lineJoin = 'round';
    context.beginPath();
    for (const [x, y] of line) context.lineTo(x, y);
    context.stroke();
    paintHead(line);
  }

  function paintHead(line) {
    const [x, y] = line.at(-1);
    // A point some pixels back gives a steady direction.
    const before = line.findLast((point) => Math.hypot(x - point[0], y - point[1]) > 14) || line[0];
    const angle = Math.atan2(y - before[1], x - before[0]);
    context.beginPath();
    for (const [turn, length] of [[0, 16], [2.3, 15], [-2.3, 15]]) {
      context.lineTo(x + length * Math.cos(angle + turn), y + length * Math.sin(angle + turn));
    }
    context.fill();
  }

  function fadeOut() {
    if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
      points = [];
      paint(points, 0);
      return;
    }
    const start = performance.now();
    const step = (now) => {
      const opacity = Math.min(1, 1 - (now - start) / FADE_MILLISECONDS);
      if (opacity <= 0) points = [];
      paint(points, Math.max(0, opacity));
      if (opacity > 0) frame = window.requestAnimationFrame(step);
    };
    frame = window.requestAnimationFrame(step);
  }

  function show(keys, name, lines = []) {
    const title = document.createElement('strong');
    if (keys) {
      const symbols = document.createElement('i');
      symbols.textContent = arrows(keys);
      title.append(symbols, ' ');
    }
    title.append(name);
    const rows = lines.map((line) => {
      const row = document.createElement('div');
      row.textContent = line;
      return row;
    });
    hud.replaceChildren(title, ...rows);
  }

  // Like the app: the action so far and up to three gestures that go on from here.
  function showProgress() {
    const keys = recognizer.directions();
    const state = recognizer.isOverflowed() ? 'overflow' : keys;
    if (state === shownDirections) return;
    shownDirections = state;
    if (recognizer.isOverflowed()) {
      show('', 'Too many turns');
    } else if (keys) {
      const match = gestures.find((gesture) => gesture.keys === keys);
      const next = gestures
        .filter((gesture) => gesture.keys !== keys && gesture.keys.startsWith(keys))
        .sort((a, b) => a.keys.length - b.keys.length || order(a.keys) - order(b.keys))
        .slice(0, 3);
      show(keys, match ? match.name : '', next.map((gesture) => `${arrows(gesture.keys)}  ${gesture.name}`));
    }
  }

  function showResult() {
    const keys = recognizer.directions();
    const match = gestures.find((gesture) => gesture.keys === keys);
    if (recognizer.isOverflowed()) {
      show('', 'Too many turns', ['Gesto ignores scribbles']);
    } else if (!keys) {
      show('', 'Just a click', ['The context menu opens as usual']);
    } else if (match) {
      show(keys, match.name);
      highlight(keys);
    } else {
      show(keys, 'No global action', ['Give it a shortcut of your own']);
    }
    announcement.textContent = [...hud.children].map((row) => row.textContent).join('. ');
  }

  function highlight(keys) {
    window.clearTimeout(highlightTimer);
    for (const card of cards) card.classList.toggle('hit', card.dataset.gesture === keys);
    if (keys) highlightTimer = window.setTimeout(() => highlight(''), HIGHLIGHT_MILLISECONDS);
  }

  function addPoint(event) {
    const box = pad.getBoundingClientRect();
    const point = [event.clientX - box.left, event.clientY - box.top];
    points.push(point);
    recognizer.append(...point);
  }

  function cancel() {
    if (pointer === null) return;
    pointer = null;
    show('', 'Draw again');
    fadeOut();
  }

  pad.addEventListener('pointerdown', (event) => {
    const isOtherButton = event.pointerType === 'mouse' && event.button !== 0 && event.button !== 2;
    if (pointer !== null || isOtherButton) return;
    event.preventDefault();
    pad.setPointerCapture(event.pointerId);
    window.cancelAnimationFrame(frame);
    pointer = event.pointerId;
    isUsed = true;
    points = [];
    shownDirections = null;
    recognizer = createRecognizer();
    hint.hidden = true;
    highlight('');
    show('', 'Drawing');
    addPoint(event);
    paint(points, 1);
  });
  pad.addEventListener('pointermove', (event) => {
    if (event.pointerId !== pointer) return;
    addPoint(event);
    showProgress();
    paint(points, 1);
  });
  pad.addEventListener('pointerup', (event) => {
    if (event.pointerId !== pointer) return;
    pointer = null;
    showResult();
    fadeOut();
  });
  pad.addEventListener('pointercancel', cancel);
  window.addEventListener('blur', cancel);
  // The right button draws here, so the menu of the browser stays closed.
  pad.addEventListener('contextmenu', (event) => event.preventDefault());

  field.hidden = false;
  new ResizeObserver(resize).observe(pad);
})();
