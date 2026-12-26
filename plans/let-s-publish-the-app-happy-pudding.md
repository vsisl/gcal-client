# Flatpak: a download on GitHub releases, with updates from our own repository

## Context

The owner wants a Flatpak of the app, and future versions must arrive by themselves.

Flathub is not used (owner's decision, 2026-12-26). Reasons:
- Flathub's Generative AI policy: manifests "must not contain AI-generated or AI-assisted
  content", AI tools must not open or automate its pull requests, and AI-written app code
  must be disclosed; reviewers may reject for it. Most of this app is written with Claude.
- Flathub builds from public source with no secrets, so the sign-in key could not be built
  in without putting it in a public manifest (against "the key is never in a repository").

So:
- Each release attaches `gcal-client-<version>-<arch>.flatpak` (x86_64, aarch64) to the
  GitHub release. The user downloads it and opens it (GNOME Software / Discover) or runs
  `flatpak install --user <file>`.
- The bundle names our own signed Flatpak repository. After the first install, updates
  come from there automatically (`flatpak update`, GNOME Software, Discover).
- The repository is static files on this project's **GitHub Pages**, made by the release
  workflow. Its address is on the owner's domain: **`https://flatpak.vaclavsisl.cz/`**
  (CNAME → `vsisl.github.io`). The website's project page links to the download.
- Moving to another domain later: publish the repo at the new address too, and set
  `flatpak build-update-repo --redirect-url=<new>` on the old one. Installed copies then
  change their remote to the new address on their next update. Keep the old address
  working for some months. (A note on this goes into `packaging/flatpak/README.md`.)
- The runtime (`org.freedesktop.Platform`) comes from Flathub's repository on install
  (`--runtime-repo`); that is only the shared base, not the app.

## Steps (one commit each, on branch `flatpak`)

1. **Manifest** `packaging/flatpak/io.github.vsisl.gcal_client.yml`
   - Runtime and SDK `org.freedesktop.Platform//26.08` (newest; 25.08 is the older one),
     SDK extension `org.freedesktop.Sdk.Extension.rust-stable`, command `gcal-client`.
   - Offline build (best practice): crates from `cargo-sources.json`, made by
     `flatpak-cargo-generator.py` (flatpak-builder-tools, pinned commit + sha256, as the
     workflow does with appimagetool). Generated from `Cargo.lock` at build time, not
     committed, so it cannot go stale. `cargo --offline build --release -p gcal-client`.
   - Installs the binary, `.desktop`, metainfo, SVG and 256px PNG icon from `packaging/`
     (same files as `build-appimage.sh`).
   - Sign-in key: a source `key.env` (gitignored; CI writes the two secrets into it,
     empty otherwise). The build sources it. Its contents do not go into the
     `manifest.json` that flatpak-builder puts in the app; only its name does.
   - `finish-args`: `--share=ipc`, `--socket=wayland`, `--socket=fallback-x11`,
     `--device=dri`, `--share=network` (Google, sign-in redirect on localhost),
     `--talk-name=org.freedesktop.Notifications` (notifications and their clicks, called
     directly in `worker.rs`), `--talk-name=org.kde.StatusNotifierWatcher` (tray, ksni;
     plus an `--own-name` for the item if the test shows it is needed). Nothing for the
     keyring (oo7 uses the Secret portal) or the browser (OpenURI portal through
     `xdg-open`). The app's own bus name (`instance.rs`) is its ID, allowed by default.
   - `packaging/flatpak/build.sh`: local build helper (makes an empty `key.env` if absent).

2. **Autostart in the sandbox** (`crates/app/src/autostart.rs`)
   - A file in `~/.config/autostart` written from the sandbox lands in `~/.var/app/…` and
     does nothing. In a Flatpak (`/.flatpak-info` exists) ask the Background portal
     (`RequestBackground`, autostart, command line `gcal-client --hidden`) instead.
     Prefer `ashpd`, which is already in `Cargo.lock`; otherwise a direct zbus call.
   - The portal cannot be asked whether autostart is on: keep the choice in the app's
     settings when in a Flatpak.
   - Tests: the decision "Flatpak or not" and what is asked for, without the bus.

3. **Metainfo** (`packaging/io.github.vsisl.gcal_client.metainfo.xml`)
   - `<releases>` for 0.1.0–0.3.0 (dates from the tags), homepage → the owner's page,
     `vcs-browser`, `<screenshots>` from `screenshots/` (URLs at a tag), `<branding>`.
   - Check the GitHub URLs (`vsisl/gcal-client` vs remote `google-calendar-client`).
   - `appstreamcli validate` and `desktop-file-validate` in CI.

4. **Release workflow** (`.github/workflows/release.yml`), new jobs beside the AppImage:
   - `flatpak` (matrix x86_64 on `ubuntu-24.04`, aarch64 on `ubuntu-24.04-arm`):
     apt-installs `flatpak flatpak-builder`, adds Flathub (user), builds into an OSTree
     repo, makes an unsigned bundle, installs it and checks `flatpak run … --version`
     (and on a tag, "sign-in key: built in"). Keeps repo + bundle with the run. Runs on
     `main`, tags and by hand, like the AppImage.
   - `publish` (tag only) also: merge both arches into one repo, sign commits and
     summary with the GPG key (`flatpak build-sign`, `build-update-repo --gpg-sign
     --generate-static-deltas`), make the final bundles with `--repo-url`, `--gpg-keys`
     and `--runtime-repo`, attach them to the release.
   - `pages` (tag only, `pages: write`, `id-token: write`): `actions/upload-pages-artifact`
     + `actions/deploy-pages` with the repo, `gcal-client.flatpakrepo`,
     `io.github.vsisl.gcal_client.flatpakref`, a short `index.html`, and `CNAME`. Each
     release deploys a fresh repo with only the newest version (clients need no history).
   - GitHub's own actions only, as now.

5. **Docs**: README "Install" (Flatpak first or beside AppImage; where data and
   `client.toml` live in the sandbox: `~/.var/app/io.github.vsisl.gcal_client/…`;
   moving from the AppImage means one new sign-in per account, since the sandbox has its
   own keyring), `packaging/flatpak/README.md` (how the repo works, key rotation, domain
   move), AGENTS.md and the master plan (packaging decision: own Flatpak repo, not
   Flathub, and why), `plans/m5-desktop.md` note closed.

## What the owner does (cannot be done by me)

- Make the signing key and store it (one-liner given at that step); public key is
  committed as `packaging/flatpak/repo.gpg`. Secrets: `FLATPAK_GPG_PRIVATE_KEY`.
- DNS: CNAME `flatpak.vaclavsisl.cz` → `vsisl.github.io`; Settings → Pages: source
  "GitHub Actions", custom domain, "Enforce HTTPS".
- Website (`VS-des-website`): a "Flatpak" download link on the project page (I draft
  the text). The privacy policy does not change: the app reads and keeps the same data.
- Allow pushes; tag the release.

## Verification

- `cargo fmt --check`, `clippy -D warnings`, `cargo test --workspace` (autostart tests).
- Local, after the owner allows `flatpak install --user flathub org.flatpak.Builder`
  and the 26.08 SDK: build with `build.sh` (no key), `flatpak install --user` the bundle,
  `flatpak run io.github.vsisl.gcal_client --version`, open the window (no key → nothing
  reaches Google), screenshot it.
- Update path, locally: build version A into a repo served by `python3 -m http.server`,
  install a bundle pointing at it, build version B, `flatpak update`, check `--version`.
- Manual checklist for the owner, on the installed Flatpak: sign-in in the browser,
  keyring after restart, notification and its click, tray icon and menu, autostart
  on/off (entry appears in host `~/.config/autostart`), second start shows the window.
- CI: a run by hand (Actions → Release → Run workflow) on the branch before the PR, as
  AGENTS.md asks for packaging changes. Pages and signing are proven only by the first
  tag; check `flatpak remote-ls` against `https://flatpak.vaclavsisl.cz/` after it.
- PR → CI green → Codex review → post → fix or file issues.

Not testable by me: the portal's keyring on the owner's desktop (needs a Secret portal
backend, e.g. gnome-keyring), the tray on GNOME without an extension.
