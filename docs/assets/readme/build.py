#!/usr/bin/env python3
"""Draws the animated README pictures. Run: pip install fonttools brotli && python3 build.py

GitHub strips scripts and web fonts from READMEs, so each picture is a plain SVG that moves
with CSS, and its words are drawn as outlines from the fonts in web/site/assets/fonts.
Visitors who ask their system for less motion see the finished state.
"""
import random
from pathlib import Path

from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

HERE = Path(__file__).resolve().parent
FONTS = HERE.parents[2] / "web/site/assets/fonts"
INK, INK2, YELLOW, BLUE, RED, PAPER = "#0B0B0C", "#18181B", "#FFD400", "#2F6BFF", "#D7261E", "#F4F0E6"
STILL = "@media(prefers-reduced-motion:reduce){*{animation:none!important}}"
_cache = {}


def font(name, weight):
    if (name, weight) not in _cache:
        f = instantiateVariableFont(TTFont(FONTS / f"{name}-latin-wght-normal.woff2"), {"wght": weight})
        _cache[name, weight] = (f, f.getGlyphSet(), f.getBestCmap(), f["head"].unitsPerEm)
    return _cache[name, weight]


def text(words, x, y, size, fill, name="saira", weight=900, track=0.0, anchor="start"):
    """Returns (svg path, width)."""
    _, glyphs, cmap, upm = font(name, weight)
    k, pen = size / upm, SVGPathPen(glyphs, ntos=lambda v: f"{v:.1f}".rstrip("0").rstrip("."))
    names = [cmap[ord(c)] for c in words]
    width = sum(glyphs[n].width * k + track * size for n in names)
    at = x - (width if anchor == "end" else width / 2 if anchor == "middle" else 0)
    for n in names:
        glyphs[n].draw(TransformPen(pen, (k, 0, 0, -k, at, y)))
        at += glyphs[n].width * k + track * size
    return f'<path fill="{fill}" d="{pen.getCommands()}"/>', width


def t(*args, **kw):
    return text(*args, **kw)[0]


def mark(x, y, u, guard=YELLOW, home="#fff", person=BLUE):
    return (f'<g transform="translate({x:.1f} {y:.1f}) scale({u:.3f})"><path fill="{guard}" d="M0 18H12V42H30V18H42V54H0Z"/>'
            f'<path fill="{home}" d="M0 0H12V12H0Z"/><circle fill="{person}" cx="36" cy="6" r="6"/></g>')


def save(name, w, h, css, body, label):
    (HERE / name).write_text(
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}" role="img" aria-label="{label}">'
        f"<title>{label}</title><style>{css}{STILL}</style>{body}</svg>\n", encoding="utf-8")


def header():
    w, h, loop, scan0, scan = 1280, 600, 14, 4.2, 2.4
    left, right, u = 700, 1212, 7.4
    ux, uy = (left + right - 42 * u) / 2, h - 54 * u - 62
    rnd = random.Random(7)
    pitch = 512 / 9
    spots = []
    for j in range(10):
        for i in range(9):
            x, y = left + (i + .5) * pitch, 44 + j * pitch
            if not (ux - 22 < x < ux + 42 * u + 22 and uy - 22 < y < uy + 54 * u + 22):
                spots.append((x, y))
    shapes = ["M-9-12H4L9-7V12H-9Z", "M-11-11H11V11H-11Z", "M0-12L12 10H-12Z", "M-11-9H11V-4H-11ZM-11-2H5V3H-11ZM-11 5H8V10H-11Z", "M-11 0A11 11 0 1 0 11 0A11 11 0 1 0-11 0Z"]
    css = (
        f".i{{animation:i {loop}s cubic-bezier(.2,.8,.2,1) infinite;transform:translate(var(--a),var(--b))}}"
        "@keyframes i{0%{transform:translate(var(--x),-60px) rotate(200deg)}9%,30%{transform:translate(var(--x),var(--y)) rotate(var(--r)) scale(1.5)}"
        "37%,84%{transform:translate(var(--a),var(--b))}91%,100%{transform:translate(var(--a),var(--b)) scale(0)}}"
        f".b{{fill:{RED};animation:b {loop}s ease-in-out infinite;transform:translate(var(--a),var(--b))}}"
        "@keyframes b{0%{transform:translate(var(--x),-60px) rotate(200deg) scale(.6);fill:#66666B}9%,29.5%{transform:translate(var(--x),var(--y)) rotate(var(--r)) scale(.6);fill:#66666B}"
        f"30.5%{{transform:translate(var(--x),var(--y)) rotate(var(--r)) scale(.7);fill:{RED}}}"
        f"37%{{transform:translate({ux + 21 * u:.0f}px,{uy + 2 * u:.0f}px) scale(.8);fill:{RED}}}42%,80%{{transform:translate(var(--a),var(--b));fill:{RED}}}86%,100%{{transform:translate(var(--a),var(--b)) scale(0);fill:{RED}}}}}"
        f".l{{animation:l {loop}s linear infinite;animation-delay:-1.4s;opacity:0}}"
        f"@keyframes l{{0%,{scan0 / loop * 100:.1f}%{{transform:none;opacity:0}}{scan0 / loop * 100 + .2:.1f}%{{opacity:1;transform:none}}{(scan0 + scan) / loop * 100:.1f}%{{opacity:1;transform:translateY({h}px)}}{(scan0 + scan) / loop * 100 + .2:.1f}%,100%{{opacity:0;transform:translateY({h}px)}}}}"
        ".w{animation:w .9s cubic-bezier(.2,.8,.2,1) backwards}@keyframes w{from{transform:translateX(-60px);opacity:0}}"
    )

    def item(cls, a, b, x, y, d, fill=""):
        delay = y / h * scan - loop - 1.4
        style = f"--a:{a:.0f}px;--b:{b:.0f}px;--x:{x:.0f}px;--y:{y:.0f}px;--r:{rnd.randint(-80, 80)}deg;animation-delay:{delay:.2f}s"
        return f'<path class="{cls}" style="{style}" d="{d}"{fill}/>'

    items = ""
    for a, b in spots:
        grey = rnd.choice(["#3A3A3C", "#4A4A4E", "#66666B", "#8E8E93"])
        items += item("i", a, b, rnd.uniform(left, right), rnd.uniform(30, h - 60), rnd.choice(shapes), f' fill="{grey}"')
    s = 6 * u * .46
    caught = sorted(rnd.uniform(40, h - 90) for _ in range(9))
    bad = "".join(item("b", ux + (15 + n % 3 * 6) * u, uy + (39 - n // 3 * 6) * u, rnd.uniform(left, right), y, f"M{-s:.1f}{-s:.1f}H{s:.1f}V{s:.1f}H{-s:.1f}Z") for n, y in enumerate(caught))
    strip, sw = text("FREE · OPEN SOURCE · FOR EVERY HOME", 0, 0, 21, INK, weight=800, track=.14)
    lines = "".join(f'<g class="w" style="animation-delay:{n * .09:.2f}s">{t(line, 56, 246 + n * 92, 102, "#fff", track=-.02)}</g>' for n, line in enumerate(["One guard", "for your", "whole home"]))
    body = (
        f'<path fill="{INK}" d="M0 0H{w}V{h}H0Z"/>{mark(56, 56, .92)}{t("Hüter Home", 112, 101, 34, "#fff")}{lines}'
        f'{t("PC protection, cleanup, encrypted drives", 58, 498, 25, "#C9C9CC", name="inter", weight=450)}{t("and router security in one app.", 58, 533, 25, "#C9C9CC", name="inter", weight=450)}'
        f'{items}{mark(ux, uy, u)}{bad}<path class="l" fill="{YELLOW}" d="M{left - 40} -2H{right + 20}V2H{left - 40}ZM{left - 48}-8H{left - 32}V8H{left - 48}Z"/>'
        f'<path fill="{YELLOW}" d="M1228 0H{w}V{h}H1228Z"/><g transform="translate(1262 {(h + sw) / 2:.1f}) rotate(-90)">{strip}</g>')
    save("header.svg", w, h, css, body, "Hüter Home. One guard for your whole home: PC protection, cleanup, encrypted drives and router security in one app.")


def drive():
    w, h = 1280, 520
    types = ["Password", "Password + Google Authenticator", "Post-quantum key", "Post-quantum key + Google Authenticator"]
    loop, n = 12, len(types)
    rnd = random.Random(3)
    css = (
        f".s{{animation:s {loop}s steps(1) infinite}}@keyframes s{{" + "".join(f"{i * 100 / n:.0f}%{{transform:translateY({i * 68}px)}}" for i in range(n)) + "}"
        f".n{{animation:n {loop}s steps(1) infinite;opacity:0}}.n1{{opacity:1}}@keyframes n{{0%{{opacity:1}}{100 / n:.0f}%,100%{{opacity:0}}}}"
        f".o{{animation:o {loop / n}s steps(1) infinite}}.c{{opacity:0;animation:c {loop / n}s steps(1) infinite}}"
        "@keyframes o{0%{opacity:1}34%,100%{opacity:0}}@keyframes c{0%{opacity:0}34%,100%{opacity:1}}"
        f".g{{transform-box:fill-box;transform-origin:center;animation:g {loop / n}s cubic-bezier(.2,.8,.2,1) infinite}}"
        f"@keyframes g{{0%,28%{{transform:none;fill:#3A3A3C}}42%,96%{{transform:rotate(180deg);fill:{YELLOW}}}}}"
        "@media(prefers-reduced-motion:reduce){.o{opacity:0}.c{opacity:1}.s{transform:translateY(68px)}.n1{opacity:0}.n2{opacity:1}}"
    )
    menu = f'<path fill="{INK}" d="M56 150H756V442H56Z"/><path class="s" fill="{YELLOW}" d="M66 160H746V228H66Z"/>'
    for i, name in enumerate(types):
        y = 204 + i * 68
        menu += t(name, 92, y, 30, "#fff", weight=700)
        menu += f'<g class="n n{i + 1}" style="animation-delay:{i * loop / n - (loop if i else 0):.0f}s">{t(name, 92, y, 30, INK, weight=700)}</g>'
    x = 880
    stick = f'<path fill="#F2F2F4" d="M{x + 82} 40H{x + 238}V140H{x + 82}Z"/><path fill="#CFCFD3" d="M{x + 180} 40H{x + 238}V140H{x + 180}Z"/><path fill="{INK}" d="M{x + 110} 66H{x + 140}V92H{x + 110}ZM{x + 180} 66H{x + 210}V92H{x + 180}ZM{x} 140H{x + 320}V466H{x}Z"/>'
    for i, name in enumerate(["passport-scan.jpg", "tax-return-2026.pdf", "family-photos.zip"]):
        y = 194 + i * 44
        noise = "".join(rnd.choice("0123456789ABCDEF+/=#%&") for _ in range(17))
        stick += f'<g class="o"><circle fill="{BLUE}" cx="{x + 38}" cy="{y - 7}" r="8"/>{t(name, x + 60, y, 22, "#fff", name="inter", weight=600)}</g>'
        stick += f'<g class="c"><path fill="{YELLOW}" d="M{x + 30} {y - 15}h16v16h-16z"/>{t(noise, x + 60, y, 21, YELLOW, name="inter", weight=600)}</g>'
    stick += f'<g transform="translate({x + 30} 346) scale(2.1)"><path class="g" fill="{YELLOW}" d="M0 0H12V24H30V0H42V36H0Z"/></g>'
    save("drive.svg", w, h, css, f'<path fill="{YELLOW}" d="M0 0H{w}V{h}H0Z"/>{t("Pick how it locks", 54, 112, 64, INK, track=-.02)}{menu}{stick}',
         "A menu steps through four encryption types: password, password plus Google Authenticator, post-quantum key, and post-quantum key plus Google Authenticator. Beside it, file names on a USB stick turn into noise.")


def router():
    w, h = 1280, 520
    zones = [("Home", BLUE, 130), ("Smart devices", YELLOW, 260), ("Guests", INK, 390)]
    css = (
        "@keyframes in{from{transform:translateX(0)}to{transform:translateX(200px)}}"
        ".p{animation:in 1.6s linear infinite}"
        ".x{transform-box:fill-box;transform-origin:center;animation:x 1.6s linear infinite}@keyframes x{0%{transform:translateX(0)}84%{transform:translateX(186px)}92%{transform:translateX(186px) scale(1.9);opacity:.6}100%{transform:translateX(186px) scale(0);opacity:0}}"
    )
    paths = []
    for i, (_, _, y) in enumerate(zones):
        dy = y - 260
        css += f"@keyframes z{i}{{0%{{transform:none}}40%{{transform:translate(80px,0)}}70%{{transform:translate(80px,{dy}px)}}100%{{transform:translate(160px,{dy}px)}}}}.z{i}{{animation:z{i} 2.4s linear infinite;animation-delay:{-i * .8:.1f}s}}"
        paths.append(f"M700 260H780V{y}H860")
    body = f'<path fill="{PAPER}" d="M0 0H{w}V{h}H0Z"/><path fill="none" stroke="{INK}" stroke-width="4" d="M250 260H460{"".join(paths)}"/>'
    body += f'<circle cx="150" cy="260" r="98" fill="none" stroke="{INK}" stroke-width="8"/>{t("Internet", 150, 270, 32, INK, weight=800, anchor="middle")}'
    for d in (0, .8):
        body += f'<circle class="p" cx="254" cy="260" r="10" fill="{BLUE}" style="animation-delay:-{d}s"/>'
    body += f'<path class="x" fill="{RED}" d="M244 250h20v20h-20z" style="animation-delay:-.4s"/>'
    for i in range(3):
        body += f'<circle class="z{i}" cx="700" cy="260" r="10" fill="{BLUE}"/>'
    body += f'<path fill="{INK}" d="M460 90H700V430H460Z"/>{mark(530, 124, 2.4)}{t("Your router", 580, 330, 32, "#fff", weight=800, anchor="middle")}{t("OpenWrt + Hüter", 580, 366, 21, "#C9C9CC", name="inter", weight=500, anchor="middle")}'
    for name, colour, y in zones:
        body += f'<path fill="#fff" d="M860 {y - 52}H1224V{y + 52}H860Z"/><path fill="{colour}" d="M860 {y - 52}h18v104h-18z"/>{t(name, 908, y + 11, 34, INK, weight=800)}'
    save("router.svg", w, h, css, body, "Traffic flows from the internet to your router. Red squares, the harmful traffic, stop there. Blue dots go on to separate networks for home, smart devices and guests.")


def clean():
    w, h, loop = 1280, 520, 12
    rows = [("Temporary files", "2.3 GB found"), ("App crash records", "412 MB found"), ("Saved website files", "860 MB found"), ("Recycle bin", "1.1 GB found")]
    css = (
        f".f{{transform-origin:0 0;animation:f {loop}s linear infinite}}"
        f".d{{animation:d {loop}s steps(1) infinite}}"
        f".q{{animation:q {loop}s steps(1) infinite}}.v{{opacity:0;animation:v {loop}s steps(1) infinite}}"
        "@keyframes q{0%{opacity:1}42%,100%{opacity:0}}@keyframes v{0%{opacity:0}42%,100%{opacity:1}}"
        ".k{animation:k 1.5s ease-in-out infinite alternate}@keyframes k{from{opacity:1}to{opacity:.72}}"
    )
    for i in range(len(rows)):
        a, b = 3 + i * 9, 11 + i * 9
        css += f"@keyframes f{i}{{0%,{a}%{{transform:scaleX(0)}}{b}%,100%{{transform:none}}}}.f{i}{{animation-name:f{i}}}@keyframes d{i}{{0%{{opacity:0}}{b}%,100%{{opacity:1}}}}.d{i}{{animation-name:d{i}}}"
    css += "@media(prefers-reduced-motion:reduce){.q{opacity:0}.v{opacity:1}}"
    body = f'<path fill="{INK}" d="M0 0H{w}V{h}H0Z"/><g class="q">{t("Looking. Nothing changes.", 56, 104, 58, "#fff", track=-.02)}</g><g class="v">{t("It stops until you say so.", 56, 104, 58, "#fff", track=-.02)}</g>'
    for i, (name, found) in enumerate(rows):
        y = 186 + i * 62
        body += t(name, 56, y, 28, "#fff", name="inter", weight=600)
        body += f'<path fill="#3A3A3C" d="M470 {y - 14}h500v8h-500z"/><g transform="translate(470 {y - 14})"><path class="f f{i}" fill="{YELLOW}" d="M0 0h500v8h-500z" transform-origin="0 0"/></g>'
        body += f'<g class="d d{i}">{t(found, 1224, y, 26, "#C9C9CC", name="inter", weight=500, anchor="end")}</g>'
    body += f'<g class="v"><g class="k"><path fill="{YELLOW}" d="M56 418H354V480H56Z"/>{t("Apply selected", 205, 458, 28, INK, weight=700, anchor="middle")}</g><path fill="none" stroke="#fff" stroke-width="3" d="M371.500 419.500H551.500V478.500H371.500Z"/>{t("Not now", 461, 458, 28, "#fff", weight=700, anchor="middle")}</g>'
    save("clean.svg", w, h, css, body, "Four checks run one after another. Then the app stops and waits, with a button to apply what is selected and another to leave it.")


def button():
    label, width = text("Open the animated site", 30, 43, 25, INK, weight=700)
    w = round(width + 60)
    save("open-site.svg", w, 68, "", f'<path fill="{YELLOW}" d="M0 0H{w}V68H0Z"/>{label}', "Open the animated site")


if __name__ == "__main__":
    header(), drive(), router(), clean(), button()
