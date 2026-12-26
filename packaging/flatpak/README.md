# The Flatpak and its repository

The app is not on Flathub (see the master plan for why). Each release has a `.flatpak`
file for each processor. That file names our own Flatpak repository, so once it is
installed, updates come from there through `flatpak update`, GNOME Software or Discover.

| What | Where |
|---|---|
| Manifest | `io.github.vsisl.gcal_client.yml` |
| Local build | `build.sh <bundle file>` (needs Flatpak Builder and Flathub as a remote) |
| Public signing key | `repo.asc` |
| Private signing key | the repository's Actions setting `FLATPAK_GPG_PRIVATE_KEY`, and the owner's backup |
| Repository | `https://flatpak.vaclavsisl.cz/repo/`, on this project's GitHub Pages |
| Built and published by | `.github/workflows/release.yml`: jobs `flatpak`, `flatpak-repo`, `pages` |

## How a release reaches users

1. `flatpak` builds each processor's app into an OSTree repository, installs an
   unsigned bundle on the runner and checks that it starts.
2. `flatpak-repo` puts both processors in one repository, signs every commit and the
   summary, and makes the bundles. Each bundle names the repository's address and key.
3. On a tag, `publish` attaches the bundles to the GitHub release. Then `pages` deploys
   the repository with the files that add it (`gcal-client.flatpakrepo`,
   `io.github.vsisl.gcal_client.flatpakref`).

Each deploy holds only the newest version. Installed copies need no history to update.

## The address must not change

Installed copies look for updates at the address that was built into the bundle they
installed. The address uses the owner's subdomain (a CNAME to `vsisl.github.io`), so a
move to another host only changes the DNS record. To move to another **domain**:

1. Publish the same repository, with the same key, at the new address too.
2. Publish the old one with `flatpak build-update-repo --redirect-url=<new address>`.
   Installed copies then change their saved address on their next update.
3. Keep the old address working for some months. A copy that does not update in that
   time stays on the old address, and its user must install a new bundle once.

## The signing key

Installed copies accept only what this key signed. If the private key is lost, no
update can reach them again: users must install a new bundle by hand. To replace the
key, publish the repository signed with both keys for some months (repeat
`--gpg-sign` in `flatpak-repo`, and add the new public key with `--gpg-import` in
`build-update-repo`), then drop the old one.

## In the sandbox

- Data: `~/.var/app/io.github.vsisl.gcal_client/data/gcal-client/`. A developer's
  own key: `~/.var/app/io.github.vsisl.gcal_client/config/gcal-client/client.toml`.
- Sign-ins are kept in the sandbox's own keyring, through the Secret portal. Moving from
  the AppImage therefore means signing in to each account again.
- Starting at login goes through the Background portal (`crates/app/src/autostart.rs`).
- The permissions are explained in the manifest.
