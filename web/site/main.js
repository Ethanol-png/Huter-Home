import { initMotion, moving, onMotion, clamp } from './motion.js';
import { hero } from './hero.js';
import { story } from './story.js';
import { clean } from './clean.js';
import { drive } from './drive.js';
import { routerMap, undoDemo } from './router.js';

const $ = (id) => document.getElementById(id);
document.documentElement.classList.add('js');

// SHA-1 of the word "password", as used by the leak check. Only the first five characters are sent.
const HASH = '5BAA61E4C9B93F3F0682250B6CF8331B7EE68FD8';
[...HASH].forEach((char, i) => {
  const cell = document.createElement('i');
  cell.textContent = char;
  if (i < 5) { cell.className = 'go'; cell.style.setProperty('--i', i); }
  $('cells').append(cell);
});

initMotion();

// Each part starts on its own, so a problem in one never blanks the others.
for (const start of [
  () => hero($('hero-canvas'), $('stage')),
  () => story($('story')),
  () => clean($('clean')),
  () => drive($('usb')),
  () => routerMap($('map')),
  () => undoDemo($('undo')),
]) {
  try { start(); } catch (error) { console.error(error); }
}

// Screens from the app, as tabs. Arrow keys move between them.
const tabs = [...document.querySelectorAll('.tabs [role=tab]')];
const panel = $('shot-panel'), picture = panel.querySelector('img');
function show(tab, focus) {
  tabs.forEach((t) => { t.setAttribute('aria-selected', String(t === tab)); t.tabIndex = t === tab ? 0 : -1; });
  panel.setAttribute('aria-labelledby', tab.id);
  picture.src = tab.dataset.src; picture.alt = tab.dataset.alt;
  picture.classList.remove('swap'); void picture.offsetWidth; picture.classList.add('swap');
  if (focus) tab.focus();
}
tabs.forEach((tab, i) => {
  tab.addEventListener('click', () => show(tab));
  tab.addEventListener('keydown', (e) => {
    const next = { ArrowRight: i + 1, ArrowLeft: i - 1, Home: 0, End: tabs.length - 1 }[e.key];
    if (next === undefined) return;
    e.preventDefault();
    show(tabs[(next + tabs.length) % tabs.length], true);
  });
});

// The browser guard list arrives line by line the first time it is seen.
const sites = $('sites');
new IntersectionObserver(([e], seen) => { if (e.isIntersecting) { sites.classList.add('go'); seen.disconnect(); } }, { threshold: 0.4 }).observe(sites);

// The app picture grows to full width as it scrolls into view.
const shot = document.querySelector('.shot img');
const grow = () => {
  const p = clamp((innerHeight - shot.getBoundingClientRect().top) / (innerHeight * 0.75));
  shot.style.setProperty('--s', moving() ? 0.82 + 0.18 * p : 1);
};
addEventListener('scroll', () => requestAnimationFrame(grow), { passive: true });
onMotion(grow);
grow();
