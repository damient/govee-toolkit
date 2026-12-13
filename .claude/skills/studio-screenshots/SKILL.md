---
name: studio-screenshots
description: Capture the screens of Studio for the Studio page of the site, in each language of the site and in the dark and the light theme, on mock data. Use when the user asks to redo, refresh or add the screenshots of Studio on the site.
---

# Studio screenshots

The screenshots come from Studio on mock data: `npm run dev:mock` in `apps/studio/` answers `/api` from the fixtures in `apps/studio/mock/api/`. No govee-server runs, no light receives a command, and the configuration of the user does not show.

## Steps

1. Start the mock server. It listens on 4085 so that it does not take the port of `npm run dev`:
   - with the preview tools: `preview_start` with the name `studio-mock` (`.claude/launch.json`), or
   - in the Terminal panel: `PORT=4085 MOCK_UPSTREAM=http://127.0.0.1:4081 npm --prefix apps/studio run dev:mock`.

   `MOCK_UPSTREAM` names a running govee-server (`npm run dev` or the desktop app). The mock gets the icons of the scenes from it, through a light of the same model. The repository holds no icon. Without it, the panel shows drawn art in place of the icons.
2. Install Playwright once: `npm install` in `.claude/skills/studio-screenshots/`.
3. Run `node .claude/skills/studio-screenshots/capture.mjs` from the repository root.
   - `SHOTS=home,live` captures some shots only. `THEMES=light` captures one theme only. `LANGS=fr,de` captures some languages only (default `en,fr,de,es,it`).
   - A full run (5 shots, 2 themes, 5 languages) takes a few minutes. Run it in the background.
   - `OUT=<folder>` writes elsewhere than `site/src/assets/img/`. Write to the scratchpad first when you try a change.
4. Look at the images before you keep them: open a few with `Read`. A shot that shows the welcome, an error toast or an empty view needs a fix in the fixtures or in `prepare`.
5. Stop the mock server.

## Output

For each language, each shot and each theme, `site/src/assets/img/studio/<lang>/`:

- `govee-toolkit-studio-<shot>-<theme>.jpg`, 2880x1800 (1200x750 at a scale of 2.4).
- `govee-toolkit-studio-<shot>-<theme>-small.jpg`, 720x450, for each shot except `home`.

`site/src/pages/studio.html` and `home.html` name the image as `studio/{{lang}}/...`, so each page shows the shots of its language and of its theme. `site/lib/seo.ts` lists the shots in `STUDIO_SCREENS`, and `pstudio.shot_<shot>` in `site/content/i18n/*.json` gives the alt text. A new shot needs all three. A new language of the site needs a run with `LANGS=<lang>`.

## Languages

- The script sets the language of Studio through the settings of the mock. The text of Studio comes from its locale files.
- The mock translates the invented names (rooms, lights, scenes, tracks, pads) with `apps/studio/mock/names.json`. A key can hold `{n}` (a number) or `{x}` (a name that is translated too). A name that the table does not hold stays in English.
- The scenes of a light come from the catalog in English: their names stay in English in each language.
- `prepare` finds a button by its text in the language of the run: use `say(lang, key)` with the key of the Studio locale, and `named(lang, name)` for a name of the fixtures.

## Change the content

- The shots and the steps that prepare each one are in `SHOTS` in `capture.mjs`. Find a selector with `read_page` on the mock server in the browser pane: the buttons carry names such as `Open the controls of Desk lamp`.
- The lights, the rooms, the scenes and the tracks are in `apps/studio/mock/api/*.json`. `devices/status.json` holds the state of each light, keyed by its ID. A fixture file is the answer of `GET /api/<path>`, with `/` written as `-`.
- The mock logs `mock: no fixture for GET /api/<path>` for a route that has no file. Add the file when a screen needs it.
- Keep the fixtures invented: no real name of a room, a light, a network, a MAC address or a file path of the user.
