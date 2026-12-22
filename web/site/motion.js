// One switch for all animation. It starts from the system's reduced-motion setting,
// and the "Pause motion" button overrides it for this visitor.
const query = matchMedia('(prefers-reduced-motion: reduce)');
const listeners = new Set();
let saved = null;
try { saved = localStorage.getItem('hu-motion'); } catch { /* storage can be blocked */ }

export const moving = () => (saved ? saved === 'on' : !query.matches);

export function onMotion(fn) { listeners.add(fn); }

function apply() {
  document.documentElement.dataset.motion = moving() ? 'on' : 'off';
  const button = document.getElementById('motion');
  button.setAttribute('aria-pressed', String(!moving()));
  button.querySelector('span').textContent = moving() ? 'Pause motion' : 'Play motion';
  listeners.forEach((fn) => fn(moving()));
}

export function initMotion() {
  document.getElementById('motion').addEventListener('click', () => {
    saved = moving() ? 'off' : 'on';
    try { localStorage.setItem('hu-motion', saved); } catch { /* keep it for this visit only */ }
    apply();
  });
  query.addEventListener('change', apply);
  apply();
}

// Calls draw(seconds, deltaSeconds) each frame, only while el is on screen and motion is on.
// With motion off it calls still() once instead.
export function loop(el, draw, still) {
  let visible = false, raf = 0, last = 0, time = 0;
  const frame = (now) => {
    const dt = Math.min((now - last) / 1000, 0.05);
    last = now; time += dt;
    draw(time, dt);
    raf = requestAnimationFrame(frame);
  };
  const update = () => {
    cancelAnimationFrame(raf); raf = 0;
    if (!moving()) { still(); return; }
    if (visible && !document.hidden) { last = performance.now(); raf = requestAnimationFrame(frame); }
  };
  new IntersectionObserver(([e]) => { visible = e.isIntersecting; update(); }).observe(el);
  document.addEventListener('visibilitychange', update);
  onMotion(update);
  return update;
}

export const wait = (ms) => new Promise((r) => setTimeout(r, moving() ? ms : 0));

export const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
export const easeOut = (t) => 1 - (1 - t) ** 4;
export const easeInOut = (t) => (t < 0.5 ? 4 * t ** 3 : 1 - ((-2 * t + 2) ** 3) / 2);

export function fitCanvas(canvas) {
  const box = canvas.getBoundingClientRect(), dpr = Math.min(devicePixelRatio || 1, 2);
  canvas.width = Math.round(box.width * dpr);
  canvas.height = Math.round(box.height * dpr);
  const ctx = canvas.getContext('2d');
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  return { ctx, w: box.width, h: box.height, box };
}
