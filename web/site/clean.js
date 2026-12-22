// Deep Clean demo: scan runs by itself, then waits at the review until the visitor approves.
import { wait } from './motion.js';

export function clean(panel) {
  const $ = (id) => document.getElementById(id);
  const say = $('clean-say'), bar = $('clean-bar'), go = $('clean-go'), again = $('clean-again');
  const rows = [...$('clean-rows').children].map((li) => {
    const box = li.querySelector('input'), small = li.querySelector('small');
    return { li, box, small, ms: +li.dataset.ms, found: small.dataset.found, bad: 'bad' in small.dataset, done: li.dataset.done, preset: box.checked };
  });
  let undo = false, busy = false;

  const progress = (v) => { bar.style.transform = `scaleX(${v})`; };
  const stage = (s, text) => { panel.dataset.stage = s; say.textContent = text; };
  const picked = () => rows.filter((r) => r.box.checked);

  function label() {
    const n = picked().length;
    go.textContent = n === 1 ? 'Apply 1 change' : `Apply ${n} changes`;
    go.disabled = n === 0;
  }

  async function scan() {
    if (busy) return;
    busy = true; undo = false;
    go.disabled = again.disabled = true;
    progress(0);
    stage('scan', 'Looking. Nothing is being changed.');
    rows.forEach((r) => { r.li.className = ''; r.small.textContent = 'Waiting'; r.box.checked = r.preset; r.box.disabled = true; });
    for (const [i, r] of rows.entries()) {
      r.li.className = 'on'; r.small.textContent = 'Checking';
      progress((i + 1) / rows.length);
      await wait(r.ms);
      r.li.className = r.bad ? 'found bad' : 'found';
      r.small.textContent = r.found;
    }
    rows.forEach((r) => { r.box.disabled = false; });
    stage('review', 'It stops here until you say so.');
    again.disabled = false; busy = false;
    label();
  }

  async function apply() {
    busy = true;
    const list = picked();
    go.disabled = again.disabled = true;
    rows.forEach((r) => { r.box.disabled = true; });
    progress(0);
    stage('apply', 'Saving a restore point, then applying your picks.');
    await wait(700);
    for (const [i, r] of list.entries()) {
      r.li.className = 'on'; r.small.textContent = 'Working';
      progress((i + 1) / list.length);
      await wait(r.ms);
      r.li.className = 'ok'; r.small.textContent = r.done;
    }
    stage('done', 'Done. You can still take it all back.');
    undo = true; busy = false;
    go.textContent = 'Undo all'; go.disabled = again.disabled = false;
  }

  function undoAll() {
    undo = false;
    rows.forEach((r) => {
      if (r.li.className === 'ok') r.li.className = r.bad ? 'found bad' : 'found';
      r.small.textContent = r.found; r.box.disabled = false;
    });
    progress(0);
    stage('review', 'Everything is back where it was.');
    label();
  }

  rows.forEach((r) => r.box.addEventListener('change', label));
  go.addEventListener('click', () => (undo ? undoAll() : apply()));
  again.addEventListener('click', scan);
  const seen = new IntersectionObserver(([e]) => { if (e.isIntersecting) { seen.disconnect(); scan(); } }, { threshold: 0.35 });
  seen.observe(panel);
}
