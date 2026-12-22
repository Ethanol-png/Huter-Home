// Mark story: scrolling moves a square, a circle and a U from poster size into the Hüter mark.
import { moving, onMotion, clamp, easeInOut } from './motion.js';

export function story(section) {
  const [sq, ci, u] = section.querySelector('.shapes').children;
  const steps = [...section.querySelectorAll('li')];
  const pin = section.querySelector('.pin');
  let queued = false;

  const mix = (a, b, t) => a + (b - a) * t;
  // Each shape is placed by its top-left corner (x, y) and the size of one mark unit (k).
  const put = (el, [x, y, k]) => { el.style.transform = `translate(${x}px,${y}px) scale(${k})`; };
  const between = (a, b, t) => a.map((v, i) => mix(v, b[i], t));

  function draw() {
    queued = false;
    if (!section.classList.contains('live')) return;
    const w = pin.clientWidth, h = pin.clientHeight, narrow = w < 760;
    const p = clamp(-(section.getBoundingClientRect().top - 68) / (section.offsetHeight - h));
    const seg = (a, b) => easeInOut(clamp((p - a) / (b - a)));

    const k = narrow ? Math.min((w * 0.62) / 42, (h * 0.46) / 54) : Math.min((w * 0.34) / 42, (h * 0.74) / 54);
    const mx = narrow ? (w - 42 * k) / 2 : w * 0.95 - 42 * k - w * 0.03;
    const my = narrow ? h * 0.07 : (h - 54 * k) / 2;
    const size = narrow ? Math.min(w * 0.78, h * 0.5) : Math.min(w * 0.46, h * 0.86);
    const big = size / 12, bx = narrow ? (w - size) / 2 : w * 0.95 - size, by = narrow ? h * 0.06 : (h - size) / 2;

    const toCircle = seg(0.2, 0.38), toMark = seg(0.52, 0.76);
    put(sq, between([bx, by, big], [mx, my, k], toCircle));
    const circleBig = [bx, by, big];
    const enter = between([w + 40, circleBig[1], circleBig[2]], circleBig, toCircle);
    put(ci, between(enter, [mx + 30 * k, my, k], toMark));
    put(u, between([mx, h + 60, k], [mx, my + 18 * k, k], toMark));
    pin.style.setProperty('--fill', seg(0.6, 0.8));

    const now = p < 0.29 ? 0 : p < 0.62 ? 1 : 2;
    steps.forEach((li, i) => li.classList.toggle('on', i === now));
  }

  const ask = () => { if (!queued) { queued = true; requestAnimationFrame(draw); } };
  const mode = () => { section.classList.toggle('live', moving()); ask(); };
  addEventListener('scroll', ask, { passive: true });
  addEventListener('resize', ask);
  onMotion(mode);
  mode();
}
