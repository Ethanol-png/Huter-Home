# Hüter Home website

The animated page at https://ethanol-png.github.io/Huter-Home/. It's plain HTML, CSS and JavaScript with no build step and no requests to other servers.

## Preview it

```sh
cd web/site
python3 -m http.server 8000
```

Then open http://localhost:8000. Opening `index.html` as a file won't work, because browsers block JavaScript modules there.

## Publishing

`.github/workflows/pages.yml` publishes this folder to GitHub Pages when a change to it reaches `main`.

## When a feature moves on

Update these together, so the site and the repository never disagree:

- the module list in `index.html` (`built` once it is merged, `building`, `planned`, and a new `ready` state once something ships in a release)
- the "What's built" table in the root `README.md`
- "Before a first release" in both, when something on it is done

The app screens in `assets/app-*.webp` are photographs of `web/desktop-ui` running in a browser with sample data. Take them again when the screens change.

If the encryption changes, update "How the encryption works" in `index.html` and the root `README.md` to match `docs/formats`. If the encryption menu changes, also update `drive.js` and `docs/assets/readme/build.py`, then run `build.py` to redraw the README pictures.

## Rules for this page

- Every animation goes through `motion.js`, so the visitor's reduced-motion setting and the Pause motion button both work.
- Colours, type and shapes follow the project's design language. Red is only for harm.
- No other product is named as a competitor, and nothing is called ready before it ships.
- Public pages don't say whether something has or hasn't been tested. Advice on keeping files and routers safe stays.

Saira and Inter are used under the SIL Open Font License. The licence texts are in `assets/fonts`.
