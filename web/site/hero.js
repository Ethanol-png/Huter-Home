// Hero: loose files pile up, a scan line crosses them, clean files settle into a grid
// and the harmful ones drop into the cup of the U.
import { loop, clamp, easeOut, easeInOut, fitCanvas } from './motion.js';

const C = { yellow: '#FFD400', blue: '#2F6BFF', red: '#D7261E', white: '#fff', ink: '#0B0B0C' };
const GREYS = ['#3A3A3C', '#4A4A4E', '#66666B', '#8E8E93'];
const LOOP = 13.5, SCAN = 3.4, SCAN_LEN = 3, CLEAR = 11.4, BAD = 9;

function random(seed) {
  return () => { seed = (seed * 16807) % 2147483647; return seed / 2147483647; };
}

export function hero(canvas, stage) {
  let ctx, w, h, S, U, items = [], cell;
  const mouse = { x: -999, y: -999, on: 0 };

  function layout() {
    const f = fitCanvas(canvas);
    ({ ctx, w, h } = f);
    const r = stage.getBoundingClientRect();
    S = { x: r.left - f.box.left, y: r.top - f.box.top, w: r.width, h: r.height };
    const narrow = w < 760;
    // Mark: 42 x 54 units
    const u = Math.min((S.w * (narrow ? 0.5 : 0.62)) / 42, (S.h * (narrow ? 0.66 : 0.62)) / 54);
    U = { u, x: S.x + (S.w - 42 * u) / 2, y: S.y + S.h - 54 * u - S.h * (narrow ? 0.05 : 0.09) };

    const rnd = random(42);
    const cols = Math.max(7, Math.round(S.w / (narrow ? 44 : 62)));
    cell = S.w / cols;
    const rows = Math.floor(S.h / cell), oy = S.y + (S.h - rows * cell) / 2;
    const spots = [];
    for (let j = 0; j < rows; j++) for (let i = 0; i < cols; i++) {
      const x = S.x + (i + 0.5) * cell, y = oy + (j + 0.5) * cell, m = cell * 0.42;
      const hits = x > U.x - m && x < U.x + 42 * u + m && y > U.y - m && y < U.y + 54 * u + m;
      if (!hits) spots.push([x, y]);
    }
    const total = spots.length + BAD;
    const badSet = new Set();
    while (badSet.size < BAD) badSet.add(Math.floor(rnd() * total));
    items = [];
    let s = 0;
    for (let i = 0; i < total; i++) {
      const bad = badSet.has(i);
      const cx = S.x + S.w * (0.02 + 0.96 * rnd());
      const cy = S.y + S.h * (0.05 + 0.88 * Math.pow(rnd(), 0.8));
      items.push({
        bad, cx, cy, spot: bad ? null : spots[s++],
        kind: Math.floor(rnd() * 5), tone: GREYS[Math.floor(rnd() * GREYS.length)],
        size: cell * (0.34 + rnd() * 0.36), rot: (rnd() - 0.5) * 2.6, phase: rnd() * 6.3,
        delay: rnd() * 1.5, drop: S.h * (0.6 + rnd() * 0.6),
        ts: SCAN + ((cy - S.y) / S.h) * SCAN_LEN,
      });
    }
    // The cup is 18 units wide, so nine 6-unit squares fill three rows exactly.
    items.filter((i) => i.bad).sort((a, b) => a.ts - b.ts).forEach((it, n) => {
      it.slot = [U.x + (15 + (n % 3) * 6) * u, U.y + (39 - Math.floor(n / 3) * 6) * u];
      it.land = it.ts + 0.25 + n * 0.08;
    });
  }

  function shape(kind, s) {
    const r = s / 2;
    ctx.beginPath();
    if (kind === 0) { // file with a folded corner
      const a = r * 0.8;
      ctx.moveTo(-a, -r); ctx.lineTo(a * 0.35, -r); ctx.lineTo(a, -r * 0.45); ctx.lineTo(a, r); ctx.lineTo(-a, r);
    } else if (kind === 1) ctx.rect(-r, -r, s, s);
    else if (kind === 2) ctx.arc(0, 0, r, 0, 7);
    else if (kind === 3) { ctx.moveTo(0, -r); ctx.lineTo(r, r * 0.8); ctx.lineTo(-r, r * 0.8); }
    else { ctx.rect(-r, -r * 0.8, s, s * 0.22); ctx.rect(-r, -r * 0.1, s * 0.72, s * 0.22); ctx.rect(-r, r * 0.6, s * 0.88, s * 0.22); }
    ctx.closePath(); ctx.fill();
  }

  function draw(time) {
    const t = time % LOOP;
    ctx.clearRect(0, 0, w, h);
    const scan = (t - SCAN) / SCAN_LEN, lineY = S.y + scan * S.h;

    for (const it of items) {
      const inn = easeOut(clamp((t - it.delay) / 1.1));
      if (!inn) continue;
      let x = it.cx + Math.sin(time * 0.6 + it.phase) * 5;
      let y = it.cy + Math.cos(time * 0.5 + it.phase) * 5 - (1 - inn) * (it.drop + it.cy - S.y);
      let rot = it.rot + Math.sin(time * 0.4 + it.phase) * 0.08 + (1 - inn) * 1.5;
      let size = it.size, color = it.tone, kind = it.kind;

      if (mouse.on) {
        const dx = x - mouse.x, dy = y - mouse.y, d = Math.hypot(dx, dy) || 1;
        const push = clamp(1 - d / 150) ** 2 * 70 * clamp((it.ts - t) * 3);
        x += (dx / d) * push; y += (dy / d) * push;
      }

      if (t > it.ts) {
        if (it.bad) {
          const p = easeInOut(clamp((t - it.land) / 0.85)), q = 1 - p;
          const mx = U.x + 21 * U.u, my = U.y - 6 * U.u;
          x = q * q * x + 2 * q * p * mx + p * p * it.slot[0];
          y = q * q * y + 2 * q * p * my + p * p * it.slot[1];
          rot *= q; color = C.red; kind = 1;
          size += (U.u * 5.4 - size) * p;
          const out = clamp((t - CLEAR) / 0.5);
          size *= 1 - easeInOut(out);
        } else {
          const p = easeOut(clamp((t - it.ts) / 0.9));
          x += (it.spot[0] - x) * p; y += (it.spot[1] - y) * p;
          rot *= 1 - p; size += (cell * 0.44 - size) * p;
          const flash = clamp(1 - (t - it.ts) / 0.35);
          if (flash > 0) color = C.white;
          const out = easeInOut(clamp((t - CLEAR - ((x - S.x) / S.w) * 0.7) / 0.7));
          y += out * h * 0.25; size *= 1 - out;
        }
      }
      if (size < 0.4) continue;
      ctx.save();
      ctx.translate(x, y); ctx.rotate(rot); ctx.fillStyle = color; shape(kind, size);
      ctx.restore();
    }

    mark();

    if (scan > 0 && scan < 1) {
      ctx.fillStyle = C.yellow;
      ctx.fillRect(S.x - 24, lineY - 2, S.w + 24, 4);
      ctx.fillRect(S.x - 30, lineY - 8, 16, 16);
    }
  }

  function mark() {
    const { u, x, y } = U;
    ctx.fillStyle = C.yellow;
    ctx.beginPath();
    [[0, 18], [12, 18], [12, 42], [30, 42], [30, 18], [42, 18], [42, 54], [0, 54]].forEach(([a, b]) => ctx.lineTo(x + a * u, y + b * u));
    ctx.fill();
    ctx.fillStyle = C.white; ctx.fillRect(x, y, 12 * u, 12 * u);
    ctx.fillStyle = C.blue; ctx.beginPath(); ctx.arc(x + 36 * u, y + 6 * u, 6 * u, 0, 7); ctx.fill();
  }

  const still = () => draw(9.5);
  const host = canvas.parentElement;
  host.addEventListener('pointermove', (e) => {
    const b = canvas.getBoundingClientRect();
    mouse.x = e.clientX - b.left; mouse.y = e.clientY - b.top; mouse.on = e.pointerType === 'mouse' ? 1 : 0;
  });
  host.addEventListener('pointerleave', () => { mouse.on = 0; });

  layout();
  // Start with the pile already falling, so the first view is never empty.
  const update = loop(canvas, (t) => draw(t + 0.9), still);
  new ResizeObserver(() => { layout(); draw(9.5); update(); }).observe(canvas);
}
