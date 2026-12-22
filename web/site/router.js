// Router map: traffic flows along right-angled lines, and harmful traffic stops at the router.
import { loop, fitCanvas } from './motion.js';

const C = { blue: '#2F6BFF', red: '#D7261E', ink: '#0B0B0C' };

export function routerMap(map) {
  const canvas = document.getElementById('map-canvas');
  let ctx, w, h, inbound, zones, packets = [], bursts = [], next = 0, count = 0;

  function layout() {
    const f = fitCanvas(canvas);
    ({ ctx, w, h } = f);
    const r = {};
    map.querySelectorAll('[data-n]').forEach((n) => {
      const b = n.getBoundingClientRect();
      r[n.dataset.n] = { l: b.left - f.box.left, r: b.right - f.box.left, t: b.top - f.box.top, b: b.bottom - f.box.top, cx: (b.left + b.right) / 2 - f.box.left, cy: (b.top + b.bottom) / 2 - f.box.top };
    });
    const down = r.z1.t > r.hub.t + 40 && r.hub.t > r.net.b - 4;
    if (down) {
      inbound = [[r.net.cx, r.net.b], [r.net.cx, r.hub.t]];
      const mid = (r.hub.b + r.z1.t) / 2;
      zones = ['z1', 'z2', 'z3'].map((z) => [[r.hub.cx, r.hub.b], [r.hub.cx, mid], [r[z].cx, mid], [r[z].cx, r[z].t]]);
    } else {
      inbound = [[r.net.r, r.net.cy], [r.hub.l, r.net.cy]];
      const mid = (r.hub.r + r.z1.l) / 2;
      zones = ['z1', 'z2', 'z3'].map((z) => [[r.hub.r, r.hub.cy], [mid, r.hub.cy], [mid, r[z].cy], [r[z].l, r[z].cy]]);
    }
  }

  const length = (p) => p.slice(1).reduce((s, q, i) => s + Math.hypot(q[0] - p[i][0], q[1] - p[i][1]), 0);
  function at(p, d) {
    for (let i = 1; i < p.length; i++) {
      const s = Math.hypot(p[i][0] - p[i - 1][0], p[i][1] - p[i - 1][1]);
      if (d <= s) return [p[i - 1][0] + ((p[i][0] - p[i - 1][0]) * d) / (s || 1), p[i - 1][1] + ((p[i][1] - p[i - 1][1]) * d) / (s || 1)];
      d -= s;
    }
    return p[p.length - 1];
  }

  function wires() {
    ctx.clearRect(0, 0, w, h);
    ctx.strokeStyle = C.ink; ctx.lineWidth = 3; ctx.lineJoin = 'miter';
    for (const p of [inbound, ...zones]) {
      ctx.beginPath(); p.forEach((q) => ctx.lineTo(q[0], q[1])); ctx.stroke();
    }
  }
  function dot([x, y], bad, s = 8) {
    ctx.fillStyle = bad ? C.red : C.blue;
    ctx.beginPath();
    if (bad) ctx.rect(x - s, y - s, s * 2, s * 2); else ctx.arc(x, y, s, 0, 7);
    ctx.fill();
  }

  function draw(t, dt) {
    wires();
    if (t > next) {
      next = t + 0.42;
      count++;
      packets.push({ p: inbound, d: 0, bad: count % 4 === 0, zone: count % 3 });
    }
    for (const k of packets) {
      k.d += dt * 190;
      const len = length(k.p);
      if (k.d >= len) {
        k.dead = true;
        if (k.p === inbound) {
          if (k.bad) bursts.push({ at: at(k.p, len), t: 0 });
          else packets.push({ p: zones[k.zone], d: 0 });
        }
      } else dot(at(k.p, k.d), k.bad);
    }
    packets = packets.filter((k) => !k.dead);
    for (const b of bursts) {
      b.t += dt * 2.6;
      const s = 8 * (1 - b.t), o = 26 * b.t;
      if (s > 0) for (const [a, c] of [[-1, -1], [-1, 1], [-0.3, -1.5], [-0.3, 1.5]]) dot([b.at[0] + a * o, b.at[1] + c * o], true, s / 2);
    }
    bursts = bursts.filter((b) => b.t < 1);
  }

  function still() {
    wires();
    const L = length(inbound);
    dot(at(inbound, L * 0.35)); dot(at(inbound, L - 12), true);
    zones.forEach((z) => dot(at(z, length(z) * 0.75)));
  }

  layout();
  const update = loop(map, draw, still);
  new ResizeObserver(() => { packets = []; bursts = []; layout(); still(); update(); }).observe(map);
}

// The 90-second safety net. The demo runs about nine times faster than the real clock.
export function undoDemo(box) {
  const $ = (id) => document.getElementById(id);
  const say = $('undo-say'), ring = $('undo-ring'), num = $('undo-num');
  const tryIt = $('undo-try'), keep = $('undo-keep'), back = $('undo-back');
  let run = 0;

  const show = (left) => { num.textContent = String(left); ring.style.strokeDashoffset = String(90 - left); };
  function end(text) {
    run++;
    box.dataset.state = 'idle';
    say.textContent = text;
    const inside = box.contains(document.activeElement);
    tryIt.hidden = false; keep.hidden = back.hidden = true;
    if (inside) tryIt.focus();
    show(90);
  }
  tryIt.addEventListener('click', async () => {
    const id = ++run;
    box.dataset.state = 'run';
    say.textContent = 'New Wi-Fi settings are on. Still connected? Keep them, or do nothing and they go back.';
    tryIt.hidden = true; keep.hidden = back.hidden = false; keep.focus();
    for (let left = 90; left >= 0; left--) {
      if (id !== run) return;
      show(left);
      await new Promise((r) => setTimeout(r, 110));
    }
    if (id === run) end('No answer, so the router went back to your old settings by itself.');
  });
  keep.addEventListener('click', () => end('Kept. The backup from before the change is still there if you want it.'));
  back.addEventListener('click', () => end('Your old settings are back.'));
}
