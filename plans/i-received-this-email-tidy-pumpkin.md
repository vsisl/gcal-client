# Move the gcal-client website to www.vaclavsisl.cz

## Context

Google's review (project `gcal-client-dev`) stopped: the homepage and privacy policy are
on `vsisl.github.io`, a third-party host on a subdomain the owner cannot verify. Google
wants both on a verified domain that the owner owns. The owner has `vaclavsisl.cz`
(Next.js static export, nginx in Docker, Caddy on the VPS; `vaclavsisl.cz` redirects to
`www.vaclavsisl.cz`). Decisions of the owner:

- The project's pages belong to `VS-des-website` only. The gcal-client repo no longer
  holds a website. Old links need not keep working.
- The new pages use the same layout as the rest of the site, Google Analytics with
  consent included. So the privacy policy must also say what the website collects.
- The homepage of vaclavsisl.cz gets a small "Projects" card that links to the project.

New addresses:
- Homepage: `https://www.vaclavsisl.cz/projects/gcal-client`
- Privacy policy: `https://www.vaclavsisl.cz/projects/gcal-client/privacy`
- Authorised domain: `vaclavsisl.cz`

## Part 1: VS-des-website (branch `gcal-client-pages`, from `main`)

Style: reuse the tokens and patterns that exist (`app/globals.css`, `tailwind.config.ts`,
`font-heading`, `text-primary`, `bg-card … border-border rounded-lg`, tag pills from
`components/projects-section.tsx`, round icon links from `contact-section.tsx`). No new
dependencies (no markdown or typography plugin: the policy is written as TSX).

1. `components/project-page.tsx` (new): a shared frame for project pages: a top bar
   with a link back to `/` ("Vaclav SISL"), a `max-w-4xl` content column, and small
   styled elements for prose (`H2`, `P`, `List`, a table for the scopes). The root
   layout already gives the theme toggle, GA and the cookie banner.
2. `app/projects/gcal-client/page.tsx` (new): content of `docs/index.md`, extended to
   a real homepage: name, one-line description, what it does (several accounts in one
   view, Linux, GPL-3.0-or-later), the week screenshot plus the other three, links
   (download and instructions → GitHub README, source, privacy policy, issues), the
   "talks to Google only" sentence, the "Not affiliated with Google … trademark"
   note. `export const metadata` with its own title and description.
3. `app/projects/gcal-client/privacy/page.tsx` (new): `docs/privacy.md` word for word,
   plus a new section **"This website"**: the pages are served from the author's
   server; Google Analytics loads only after "Accept" in the cookie banner; what it
   collects (pages visited, approximate location, device and browser) and that it is
   Google's service under Google's privacy policy; how to refuse or withdraw (decline,
   or clear the site's local storage). It states plainly that the app itself sends
   nothing to the website and has nothing to do with GA. Date of last change updated.
   Questions: GitHub issues, plus `hello@vaclavsisl.cz`.
4. `public/projects/gcal-client/*.png`: the four screenshots copied from
   `google-calendar-client/docs/screenshots/` (real files, from `git lfs`; the website
   repo has no LFS).
5. `app/page.tsx` + `components/projects-section.tsx`: replace the unused old content
   of `projects-section.tsx` with a short "Projects" section with one card for
   gcal-client (name, description, tags Rust · Slint · Linux · Open source, link to
   `/projects/gcal-client`); add it to the homepage between About and Contact.
6. README of the website: one line on the project pages.

One commit per step, with the reason in the message. Ask before push. Deploy (owner, or
me when allowed): merge to `main`, push, run the Ansible tag `web-vaclavsisl` in
`MP-webserver-setup`.

## Part 2: google-calendar-client (branch `website-migration`, exists)

1. Delete `docs/index.md`, `docs/privacy.md`, `docs/google7d20fb683ac7b8d5.html`.
   Move `docs/screenshots/` to `screenshots/` (the README uses them; they are not the
   website) and update `README.md` and `tools/demo/screenshots.py` to the new path.
2. `README.md`: link to the homepage, and the privacy policy link → the new URL.
3. `AGENTS.md`: remove `docs` from the Layout table, add `screenshots`; drop the Git
   LFS rule about Pages; say the homepage and policy are in the `VS-des-website` repo.
4. `plans/google-review.md`: "Where it stands" gets the 2026-12 finding and the move;
   checklist items with the new URLs and authorised domain; new reply text (below).
5. Checks: `cargo fmt --all --check`, `cargo clippy … -D warnings`, `cargo test
   --workspace` (nothing in Rust changes, but the rule holds). Pull request, CI green,
   Codex review per AGENTS.md, post it, act on it. Merge only after the new site is
   live.
6. After merge (ask first): switch GitHub Pages off:
   `gh api -X DELETE repos/vsisl/gcal-client/pages`.

## Part 3: Google (owner; I can fill forms in the Playwright browser if the owner signs in)

1. Search Console: add a **Domain** property `vaclavsisl.cz`, verified by a DNS TXT
   record at the registrar, with the same Google account that owns the Cloud project.
2. Cloud Console → Google Auth Platform → Branding: homepage and privacy policy to the
   new URLs; authorised domains: add `vaclavsisl.cz`, remove `vsisl.github.io`. Save;
   "Verify branding".
3. Reply to Google's e-mail (draft):

   > The homepage and privacy policy now are on a domain that we own and verified in
   > Search Console: https://www.vaclavsisl.cz/projects/gcal-client and
   > https://www.vaclavsisl.cz/projects/gcal-client/privacy. The Branding page in the
   > Cloud Console is updated with these URLs and the authorised domain vaclavsisl.cz.

4. Update memory `google-review-state` with the new state.

## Verification

- Website: `npm run build` passes; `out/projects/gcal-client.html` and
  `out/projects/gcal-client/privacy.html` exist. `docker compose up --build`, then
  Playwright: open `/`, `/projects/gcal-client`, `/projects/gcal-client/privacy` in light
  and dark theme and on a narrow window; look at the screenshots; check every link and
  image (no 404 in the network log); check `/projects/gcal-client/` (trailing slash)
  too, and fix in `nginx.conf` if it gives 404.
- Text check: diff the policy page's text against `docs/privacy.md` as it was before the
  move (`git show af25277:docs/privacy.md`); only the new section, the date and the
  contact address may differ.
- After deploy: `curl -sI` the two live URLs (200, HTTPS), and
  `https://vaclavsisl.cz/projects/gcal-client` redirects to `www`.
- gcal-client: the three cargo checks; README image links render on the PR's GitHub
  page.
