// Encrypted drive demo. It scrambles file names on screen; it doesn't encrypt anything.
import { moving, onMotion, loop } from './motion.js';

const TYPES = {
  pass: ['Your password.', 'A lost or stolen stick, as long as the password is strong.', 'It already uses 256-bit encryption, which quantum computers aren’t expected to break.'],
  totp: ['Your password and the six-digit code from your phone.', 'A stolen or copied stick, even if the thief knows your password.', 'This is the recommended choice. The secret behind the codes is never stored on the stick. On a PC the drive hasn’t seen before, you also type the setup key from your recovery card.'],
  pq: ['A key file you keep somewhere else, with its own passphrase.', 'Someone copying the drive today to attack it with a future quantum computer.', 'It pairs ML-KEM-768 with X25519, so it still holds if one of the two is ever broken.'],
  pqtotp: ['Your key file, its passphrase and the six-digit code from your phone.', 'Both of those at once: a copied drive, and a future quantum computer.', 'It’s the most to carry and the most to lose. Keep the recovery code somewhere safe.'],
};
const FILES = ['passport-scan.jpg', 'tax-return-2026.pdf', 'family-photos.zip', 'house-keys.txt'];
const GLYPHS = '0123456789ABCDEF+/=#%&';

export function drive(box) {
  const $ = (id) => document.getElementById(id);
  const list = $('files'), button = $('lock'), say = $('usb-say');
  const cells = [];
  for (const name of FILES) {
    const li = document.createElement('li');
    [...name].forEach((char, i) => {
      const s = document.createElement('span');
      s.textContent = char; li.append(s);
      cells.push({ s, char, at: i });
    });
    list.append(li);
  }

  let run = 0;
  function set(locked) {
    box.dataset.locked = String(locked);
    button.textContent = locked ? 'Unlock the drive' : 'Lock the drive';
    say.textContent = locked ? 'Locked. Whoever finds this stick sees only noise.' : 'Unlocked. Anyone who finds this stick can read it.';
    const id = ++run, start = performance.now();
    const noise = () => GLYPHS[Math.floor(Math.random() * GLYPHS.length)];
    const step = (now) => {
      if (id !== run) return;
      const t = moving() ? (now - start) / 1000 : 9;
      let going = false;
      for (const c of cells) {
        const settle = 0.25 + c.at * 0.035;
        if (t < settle) { going = true; if (t > c.at * 0.02) c.s.textContent = noise(); }
        else if (!c.set || c.set !== id) { c.s.textContent = locked ? noise() : c.char; c.set = id; }
      }
      if (going) setTimeout(() => requestAnimationFrame(step), 45);
    };
    requestAnimationFrame(step);
  }
  button.addEventListener('click', () => set(box.dataset.locked !== 'true'));

  $('method').addEventListener('change', (e) => {
    const [open, good, know] = TYPES[e.target.value];
    $('ex-open').textContent = open; $('ex-good').textContent = good; $('ex-know').textContent = know;
    box.dataset.method = e.target.value;
    set(true);
  });
  $('cipher').addEventListener('change', () => set(true));

  // A made-up code that changes on the same 30-second clock as a real authenticator app.
  const code = $('code'), ring = $('ring');
  let slot = -1;
  const tick = () => {
    const now = Date.now() / 1000, next = Math.floor(now / 30);
    ring.style.strokeDashoffset = String(Math.floor(now % 30));
    if (next !== slot) {
      slot = next;
      const n = String((next * 7919 + 104729) % 1000000).padStart(6, '0');
      code.textContent = `${n.slice(0, 3)} ${n.slice(3)}`;
    }
  };
  tick(); setInterval(tick, 1000);

  // Lattice: ML-KEM hides the key as the nearest point in a grid like this one.
  const svg = $('lattice'), NS = 'http://www.w3.org/2000/svg';
  const add = (tag, attrs) => { const e = document.createElementNS(NS, tag); for (const k in attrs) e.setAttribute(k, attrs[k]); svg.append(e); return e; };
  const pts = [];
  for (let j = 0; j < 4; j++) for (let i = 0; i < 10; i++) {
    const x = 4 + i * 17 + (j % 2) * 7, y = 5 + j * 15.3;
    pts.push([x, y]); add('circle', { cx: x, cy: y, r: 2, fill: '#0B0B0C' });
  }
  const line = add('path', { fill: 'none', stroke: '#2F6BFF', 'stroke-width': 3 });
  const dot = add('circle', { r: 6, fill: '#2F6BFF' });
  const path = [31, 22, 13, 24, 15, 6, 17, 28, 39];
  const place = (t) => {
    const f = (t * 1.1) % (path.length + 1), i = Math.min(Math.floor(f), path.length - 2), k = Math.min(1, Math.max(0, f - i));
    const a = pts[path[i]], b = pts[path[i + 1]], e = Math.min(1, k * 1.6);
    const x = a[0] + (b[0] - a[0]) * e, y = a[1] + (b[1] - a[1]) * e;
    dot.setAttribute('cx', x); dot.setAttribute('cy', y);
    line.setAttribute('d', 'M' + path.slice(0, i + 1).map((n) => pts[n].join(' ')).join('L') + `L${x} ${y}`);
  };
  loop(svg, place, () => place(path.length - 1.01));

  // Lock it once by itself when it first comes into view.
  const seen = new IntersectionObserver(([e]) => {
    if (e.isIntersecting) { seen.disconnect(); setTimeout(() => set(true), moving() ? 900 : 0); }
  }, { threshold: 0.5 });
  seen.observe(box);
}
