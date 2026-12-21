# Getting the app reviewed by Google

Why: until Google has verified the app, every user has to create a Google Cloud project
and a sign-in key of their own (README, "Your own Google sign-in key"), and Google ends
each sign-in after seven days. After verification the project ships one key, and a user
only signs in.

This file is the owner's checklist. What is written here about Google's rules comes from
Google's pages as read in November 2026; the Cloud Console says what is asked for at the
time, and it has the last word.

## Where it stands (2026-12-21)

**Verified on 2026-12-21.** Google's e-mail: "We've approved your OAuth App Verification
request for project 69637196069 (gcal-client-dev)" for `calendar`, `contacts.readonly`,
`contacts.other.readonly` and `directory.readonly` (`userinfo.profile` is not
sensitive and was not reviewed). Google's reminders: a new scope, or any change of the
consent screen (also a logo), needs a new verification; keep the project's owners and
editors up to date, as Google writes to them. GitHub Pages is switched off.

What is left is in "After verification" below.

The history of the review follows.

**Done 2026-12-21:** the second video (recorded 2026-12-20 with the owner's personal
account, a one-time exception, and the real Workspace account; blurred with
`tools/demo/blur.py`; the full `calendar` scope is kept) is on YouTube, unlisted, and its
link replaced the first video's on Data Access (the Console asked to confirm that this
updates the request). The link itself is kept out of this public file.

**Google's finding on Branding** (Verification Center, reviewed 2026-12-19): "Your logo
does not uniquely identify your brand and identity". The logo was the app's icon (a
calendar sheet with coloured bars). Removed from Branding on 2026-12-21 (confirmed): the
consent page shows the app's name only, and no logo has to be approved. The app and
the AppImage keep their icon. A logo of the app's own can be added later; it then needs
Google's approval.

The other steps in the Verification Center on 2026-12-21: homepage requirements
complete; privacy policy, app functionality, data access and minimum scopes in
progress.

**Next:** the owner replies on the e-mail thread with one text that covers the logo,
the hosting, the new video and the checklist (drafted from "The answer to Google" and
"The answer to the hosting finding" below).

**Google's answer of 2026-12-01:** the homepage and privacy policy "should not be
hosted on a third-party hosting platform where you can't verify that you own your
subdomain" (`vsisl.github.io`). Update them in the Cloud Console to URLs on a verified
domain that the owner owns, then **reply to that e-mail** to confirm, or the review
does not go on.

**Done 2026-12-19:** both pages moved to the owner's website (repository
`VS-des-website`, deployed with the Ansible tag `web-vaclavsisl` of
`MP-webserver-setup`), and the website was removed from this repository:

- Homepage: `https://www.vaclavsisl.cz/projects/gcal-client`
- Privacy policy: `https://www.vaclavsisl.cz/projects/gcal-client/privacy` (same text,
  plus a section on the website itself, which uses Google Analytics after consent)

**Next:**

1. ~~Deploy the website (merge `gcal-client-pages` into `main`, push, run the tag) and
   check that both URLs answer 200 over HTTPS.~~ Done 2026-12-19 (website commit
   72f7bdc): both answer 200, the bare domain redirects to `www`.
2. ~~**Search Console**: a *Domain* property `vaclavsisl.cz`.~~ Already there: added
   on 2025-11-17, "You are a verified owner", same Google account as the Cloud project.
3. ~~**Branding** (Cloud Console, project `gcal-client-dev`): the two URLs above;
   authorised domains: add `vaclavsisl.cz`, remove `vsisl.github.io`.~~ Saved on
   2026-12-19 at about 20:51; the Console asked to confirm that this updates the
   pending verification request. No "Verify branding" or "Publish branding" button is
   offered while the request is under review: the Verification Center says "Your
   branding and data access are currently under review", with "Homepage requirements"
   as the step in progress. If a "Publish branding" button appears after Google's
   check, press it within seven days (Google's instructions), or the values stay a
   draft.
4. ~~Reply to Google's e-mail with the text in "The answer to the hosting finding".~~
   Sent by the owner on 2026-12-20.
5. ~~Merge this repository's pull request~~ (PR 30, merged 2026-12-20), then switch
   GitHub Pages off (`gh api -X DELETE repos/vsisl/gcal-client/pages`): done 2026-12-21.

## Where it stood (2026-11-30)

**Submitted on 2026-11-19 at about 21:47** (branding as an appeal, since the automatic
check refused the `github.io` homepage twice; the four scopes below; the first video;
"No" to the whole questionnaire).

**Google's answer, 2026-11-21:** an automated e-mail with Google's whole checklist
(least privilege, production-ready scopes, a reason per scope saying why nothing
narrower works, a video showing every scope at work and each write reflected in the
user's Google account, consent page with every scope readable, test access, a privacy
policy covering access, use, sharing, protection, retention and deletion). It names no
finding, but the review does not go on until the request is updated or the e-mail is
answered. Measured against it, the first submission falls short in three ways: the
video never shows a change in Google Calendar itself, never shows the directory at
work, and never shows the directory's consent page; the privacy policy said little
about protection and retention.

**Decided by the owner, 2026-11-30:**

- **Keep the full `calendar` scope.** The narrower `calendar.events` +
  `calendar.calendarlist` would cover what the app does today; the full scope is kept
  because the app is to have the web app's features, and the next milestones need
  calendars, sharing and settings (M7), free/busy (M4) and settings (M2). The reason
  given to Google says so openly (table below). If Google insists on narrower scopes,
  switch to those two; the code uses nothing else today.
- **The directory stays**, and is shown at work in the video with the owner's own
  Workspace account, read-only; the owner blurs personal data before uploading.
- **Profile pictures go into this round** (`userinfo.profile`, not sensitive), so that
  the branch needs no round of its own later.

**Next:**

1. Merge PR #22 (`release-appimage`) and then the profile pictures (issue #26) into
   `main`, each through its pull request with a Codex review; then switch GitHub Pages
   to `main` (Settings → Pages), so that the new privacy policy is online.
2. ~~**Data Access**: add `https://www.googleapis.com/auth/userinfo.profile`; replace the
   reasons with the table below.~~ Done 2026-11-30 (the shorter text below).
3. Record the new video (below, "The second video"), upload it unlisted.
4. **Verification Center**: update the request with the new reasons and the new video,
   and answer Google's e-mail with the text in "The answer to Google".

## What Google will look at

Five permissions. Four are **sensitive** (none is "restricted", so no paid security
assessment is needed); `userinfo.profile` is not sensitive and needs no reason.

| Scope | Why the app needs it (the text to give Google) |
|---|---|
| `https://www.googleapis.com/auth/calendar` | gcal-client is a desktop replacement for the Google Calendar website, for people with several Google accounts. Today it shows all the calendars of each account, lets the user create, edit, move and delete events (also single occurrences and parts of repeating series), answer invitations, invite guests, add video meetings, and add calendars to the list or take them off. The narrower calendar.events and calendar.calendarlist scopes would cover only these; the app's published roadmap (the features of the Calendar website, which users expect from it) adds creating and deleting calendars, sharing them, the user's calendar settings and free/busy times for finding a meeting time, which need calendar.calendars, calendar.acls, calendar.settings.readonly and calendar.freebusy. Asking for the one scope that covers the Calendar website's functions avoids asking every user for a new permission with each of these features. |
| `https://www.googleapis.com/auth/contacts.readonly` | When the user types a name in an event's guests field, the app suggests matching contacts (name, e-mail address and picture), as Google Calendar's own guests field does, and shows the pictures of an event's guests who are among the contacts. Read-only; nothing is stored, pictures are kept in memory while the app runs. Optional: the app works without it. |
| `https://www.googleapis.com/auth/contacts.other.readonly` | The same suggestions (name and e-mail address) for people the user has corresponded with but not saved as contacts, as Google Calendar's own guests field offers. Read-only; nothing is stored. Optional. |
| `https://www.googleapis.com/auth/directory.readonly` | The same suggestions and pictures for colleagues in the user's Google Workspace directory, as Google Calendar offers in a Workspace organisation. Asked for only when the user turns it on in Settings → Permissions, never at sign-in. Read-only; nothing is stored. |
| `https://www.googleapis.com/auth/userinfo.profile` | The account's own profile picture, shown by each account in the side panel. |

Google's box for the reasons takes 1000 characters, so the table above is too long for
it. Entered on Data Access on 2026-11-30, with `userinfo.profile` added:

```
calendar: a desktop replacement for the Calendar website for people with several Google accounts. It shows each account's calendars and lets the user create, edit, move and delete events (incl. recurring), answer invitations, invite guests, add Meet links and add or remove calendars. The roadmap adds creating, deleting and sharing calendars, calendar settings and free/busy, so one full scope instead of a new permission for every feature.
contacts.readonly: suggests contacts (name, e-mail, picture) while the user types guests, as Calendar does, and shows guests' pictures.
contacts.other.readonly: the same suggestions for people the user has e-mailed but not saved.
directory.readonly: the same for colleagues in a Workspace directory; asked for only when the user turns it on in the settings.
All People API scopes are read-only and optional. Nothing is stored; pictures stay in memory while the app runs.
```

The table's longer texts are for answering a reviewer's questions by e-mail.

## The answer to Google

To be sent once steps 1–4 above are done, as a reply to the e-mail of 2026-11-21:

> Hello,
>
> Thank you for the checklist. We have gone through it and updated the request:
>
> - Scopes: each scope's reason now says which feature uses it and why a narrower one
>   is not used. Every scope is used by a feature of the build shown in the video. The
>   first sign-in asks for the calendar, contacts, other contacts and profile picture
>   together, and each but the calendar can be left unticked; the directory is asked
>   for only when the user turns it on in the settings.
> - Demo video (new link in the request): the consent page with every scope shown, each
>   write (create, edit, move, delete an event; add and remove a calendar) followed by
>   the same change in Google Calendar on the web, the contact and other-contact
>   suggestions, the directory in use with a Workspace account, and the profile
>   pictures.
> - Privacy policy (https://www.vaclavsisl.cz/projects/gcal-client/privacy): now with sections on
>   data accessed, its use, sharing, protection, and retention and deletion, and the
>   Limited Use statement.
> - Access: gcal-client is a desktop app (Linux) with no account system or server of its
>   own; the user signs in with Google only. The entry point is "Add account" in the
>   app's side panel. Source and build steps: https://github.com/vsisl/gcal-client. We
>   can provide a ready build with the project's sign-in key on request.
> - No restricted scopes, no AI/ML use, no Data Portability, Gmail, Drive or Photos APIs.
>
> Best regards

## The answer to the hosting finding

To be sent once steps 1–3 of "Where it stands" are done, as a reply to Google's e-mail
of 2026-12-01 (sent by the owner on 2026-12-20):

> Hello,
>
> Thank you. The homepage and the privacy policy are now hosted on a domain that we own
> and have verified in Google Search Console:
>
> - Homepage: https://www.vaclavsisl.cz/projects/gcal-client
> - Privacy policy: https://www.vaclavsisl.cz/projects/gcal-client/privacy
>
> The Branding page of the project in the Cloud Console is updated with these URLs and
> the authorised domain vaclavsisl.cz, and the request is submitted again.
>
> Best regards

## Checklist

Done in the repository:

- [x] A privacy policy and a homepage: since 2026-12-19 in the website repository
      `VS-des-website` (`app/projects/gcal-client/`), served at
      `https://www.vaclavsisl.cz/projects/gcal-client` and `…/privacy`. Before that
      they were `docs/` here, served by GitHub Pages; Google refused that host.
- [x] The app shows what each permission is for (Settings → Permissions…), and works
      without the optional ones.
- [x] An icon of the app's own, without anything of Google's. It was also the logo on
      the consent page until Google found that it "does not uniquely identify your
      brand" (2026-12-19); since 2026-12-21 Branding has no logo (see "Where it
      stands"). The app keeps it as its icon.

For the owner:

- [x] **The app's name**: `gcal-client` stays, decided by the owner on 2026-11-18,
      unless Google refuses it. Google's branding rules do not allow a name that
      contains a Google product name or could be taken for one, and "gcal" may be
      judged too close; if so, the name changes then (it is on the consent page, in the
      launcher and in the AppImage's file name) and the app is submitted again.
- [x] *(Replaced on 2026-12-19, see "Where it stands"; kept for the history.)*
      **The repository is public** (2026-11-18) and GitHub Pages serves the `docs`
      folder: the homepage is `https://vsisl.github.io/gcal-client/` and the policy
      `https://vsisl.github.io/gcal-client/privacy`. Until the going-public pull request
      is merged, Pages is set to the branch `release-appimage`; after the merge it must
      be switched to `main` (Settings → Pages), or the site goes away with the branch.
- [ ] **The domain `vaclavsisl.cz` is proved to be the owner's** in Google Search
      Console (a Domain property, DNS TXT record), by the account that owns the Cloud
      project. Needed for the new homepage.
- [x] *(Replaced, as above.)* **The homepage is proved to be the owner's** in Google
      Search Console (2026-11-18): the address is a "URL prefix" property, verified by the file
      `docs/google7d20fb683ac7b8d5.html`, which must stay. The whole site
      `https://vsisl.github.io/` is verified too, by the same file in the repository
      `vsisl.github.io`, because the authorised domain is the site and not the path.
- [ ] **Verify the branding** (Branding → the summary panel → "Verify branding").
      Tried on 2026-11-18 two hours after the proof of ownership: refused with "the
      website of your home page URL is not registered to you … wait 24 hours". To be
      tried again from 2026-11-19 afternoon. Tried again on 2026-11-19 at 21:40, about
      34 hours after the proof ("I have fixed the issues"): refused within seconds with
      the same message. Checked then: the Search Console property
      `https://vsisl.github.io/gcal-client/` is verified, and its owner is the same
      Google account that owns the Cloud project, so neither the waiting time nor a
      wrong account explains it. The scopes cannot be submitted before it passes. See "Where it stands" above for what to do with either answer.
- [x] In the Cloud Console (project `gcal-client-dev`), under **Google Auth Platform →
      Branding**: the app's name, the support e-mail address and the icon (120 px).
- [ ] Under **Branding**, the new homepage `https://www.vaclavsisl.cz/projects/gcal-client`,
      the privacy policy `https://www.vaclavsisl.cz/projects/gcal-client/privacy` and the
      authorised domain `vaclavsisl.cz` (replacing `vsisl.github.io`, used until
      2026-12-19); then verified and published (step 3 of "Where it stands").
- [x] Under **Data access**: the four scopes above are registered. Their reasons are
      asked for when the app is submitted.
- [x] Under **Audience**: the app is published ("In production", 2026-11-18). Sign-ins
      no longer end after seven days. Until Google has verified the app, a sign-in
      shows an "unverified app" warning and at most 100 users can ever sign in.
- [x] **The video** is recorded and uploaded to YouTube, unlisted (2026-11-18). It
      shows: the sign-in from the app with Google's consent page in English and its
      address bar in view; an event created, moved and deleted; a guest suggested from
      the contacts; one from the other contacts; the Settings → Permissions page. The
      directory is on that page only: it is not shown in use.
- [ ] **Submit for verification** and answer Google's questions by e-mail. It commonly
      takes some weeks and a few rounds.

## The video

Made with one of the owner's test accounts, so that nothing real is on screen. For a
retake:

- The account needs a saved contact and an entry under "Other contacts" whose first
  letters the script can type, and its consent page must come up in English (one of the
  two test accounts shows it in Czech whatever its language setting says).
- A test build (AGENTS.md, "Driving the window") is started on a new, empty data folder,
  so that the window opens without an account and the sign-in is part of the video.
- A script presses "Add account"; the owner answers in the browser, pausing on the
  consent page, and then clicks the app window's title bar once (the app takes keys only
  while its window is the active one). The script then creates an event named
  "AT demo event", moves it, deletes it, types the contacts' letters into the guests
  field of a new event, closes it with Cancel, and opens Settings → Permissions.
- The owner records the screen (Ctrl+Shift+Alt+R) and uploads the file.

The script is not in the repository: it was written for the one take and types letters
that fit one account's contacts.

### The second video (for Google's checklist of 2026-11-21)

What it must show that the first did not: every write followed by the same change in
Google Calendar on the web, every scope at work, and every consent page with all scopes
readable ("Show all services" opened, if Google folds them). In order:

1. **Sign-in** with the test account (English consent page) from a new, empty data
   folder: the consent page asks for calendar, contacts, other contacts and the profile.
   The account's picture then shows in the side panel (the test account needs one).
2. **Writes, each checked on the web**, with Google Calendar open in the browser as the
   same test account, refreshed after each step: create "AT demo event", rename it,
   move it, delete it; "Add a calendar" with a public holiday calendar, then take it
   off. Guests only from `@example.com`, and every question about e-mails answered
   "Don't send".
3. **Contacts**: type a contact's letters in a new event's guests field (suggestion with
   picture), then an other contact's; Cancel.
4. **Directory**, with the owner's own Workspace account, read-only: "Add account"
   (multiple accounts are the app's point), its consent page, then Settings →
   Permissions → "Allow" for the directory, its consent page, then a colleague's name
   typed in a new event's guests field of that account, a suggestion with a picture,
   and Cancel. Nothing is written with this account. Its calendars appear on screen;
   the owner blurs them and every colleague's name before uploading.

Before recording:

- The Workspace's admin may block apps Google has not verified; then the owner's
  sign-in fails at the consent page, and the directory needs an account of a
  Workspace without that block (a trial).
- The keyring is the real one: the Workspace account's sign-in made by the test app
  replaces the one of the owner's own app. Never press "Remove account" in the test
  app: it deletes that sign-in.
- The test account needs a saved contact and an "other contact" (someone it has
  e-mailed), each with letters that bring up only that person, and a profile picture.

Recording (`tools/demo/video.py` drives the app; it pauses for Enter at each step):

```sh
# The test build (AGENTS.md, "Driving the window"), on a NEW, EMPTY data folder:
SLINT_MCP_PORT=8766 XDG_DATA_HOME=<new folder> <scratch folder>/gcal-uitest &
python3 tools/demo/video.py <screenshot folder> <new folder>/gcal-client/cache.db \
    <test account> <contact letters> <other-contact letters> \
    <Workspace account> <colleague letters>
```

At each pause: do what it asks in the browser, press Enter in the terminal, and within
3 seconds click the top bar of the app's window (the app takes keys only while its
window is active, and the Enter makes the terminal the active one). The
screen is recorded with GNOME's recorder (Ctrl+Shift+Alt+R), which writes to
`~/Videos/Screencasts`. Afterwards stop the app with `pkill -x gcal-uitest`.

Blurring (`tools/demo/blur.py`, ffmpeg only, nothing leaves the computer):

```sh
# A still at a given second, to measure the rectangles on (video pixels). Stills,
# screenshots and recordings show real data: keep them outside the repository.
python3 tools/demo/blur.py frame <recording> 95 <scratch folder>/frame-95.png
# The rectangles with their times, in regions.json:
#   [{"x": 0, "y": 120, "w": 420, "h": 700, "from": 90, "to": 140}, ...]
python3 tools/demo/blur.py blur <recording> regions.json <blurred video>
```

What to blur: from the Workspace account's sign-in on, its calendars and events in
the side panel and the grid, and every colleague's name and address in the
suggestions. Check the blurred video where each region starts and ends, then upload it
to YouTube as unlisted. Its test: `uvx pytest tools/demo/test_blur.py`.

The take of 2026-12-20 (the owner's personal account in place of the test account, a
one-time exception, and the Workspace account) also needed, besides the calendars and
events of both accounts in the app and on the web: the browser's new-tab shortcuts, the
other accounts on "Choose an account", the password manager's list of saved logins
under the password field, a refused security code, and the phone models on the 2-step
page. What must stay readable: "AT demo event" (the web's evening rows and its details
card), the dialogs, the consent pages, the permissions page and the accounts' own
addresses. The regions (78 in the end, with their times) were made by a small script outside the
repository, as they belong to that one recording. To find the times, take single
frames with `blur.py frame`: a recording writes a frame only when the screen changes,
and ffmpeg's `fps` filter puts such frames at wrong times.

How the regions were checked, and what they first missed: the times of every change come
from ffmpeg's scene detection on each half of the screen
(`select='gt(scene,0.004)',showinfo`, to the millisecond), and each boundary is set just
before its frame (a value rounded to 0.1 s let a frame slip through, and one frame can
stay on screen for seconds). Then every one of those change frames (229) was taken from
the blurred video and looked at. The first rounds missed: pages fading in or out (the
fading page still shows what was blurred on it, also behind the next page), a side panel
being scrolled (its rows move out of a fixed region), the browser's address-bar history
while typing, and a list opened by the script (the editor's choice of calendar). The
final video was 78 regions; it took four rounds.

The limit of that check (Codex, PR 32): scene detection does not see every change. A
small one, such as one line of text appearing on a large still half of the screen,
stays below the threshold, so the 229 frames do not prove that every change was
looked at. The last step is therefore to watch the whole blurred video, slowly where
names or addresses come up, before it is uploaded. Also, until PR 32, `blur.py` moved
frames by up to 40 ms in the output (the delivered video by up to 36 ms): only a jitter,
as the blur decides by the input's times, and the check looked at the output's own
frames.

After verification:

- [x] Put the verified key into the releases (branch `first-release`). Google's terms
      do not let it be written into the public source, so the release workflow takes
      it from the repository's GitHub secrets `GCAL_CLIENT_ID` and
      `GCAL_CLIENT_SECRET` and builds it into the AppImage; a tag fails without it. A
      key in `~/.config/gcal-client/client.toml` keeps taking precedence, for
      developers. The key is a second Desktop client of `gcal-client-dev`, made for
      releases only (owner's decision 2026-12-21), so that the development key can be
      replaced without touching the releases and the other way round.
- [x] Take the "own key" section out of the README's installation steps (it is now
      under "Building from source").
- [ ] The owner makes the release client in the Cloud Console (Clients → Create client
      → Desktop app) and stores it in the two GitHub secrets; checks that the project's
      publishing status (Audience) is "In production".
- [x] A build by hand of the branch (Actions → Release → Run workflow, 2026-12-21):
      both AppImages report `sign-in key: built in`.
- [ ] The AppImage tried: the consent page shows no "unverified app" warning. Without
      touching `client.toml`: `XDG_CONFIG_HOME` and `XDG_DATA_HOME` on new, empty
      folders, so the built-in key is used and the real cache stays out. Sign in with
      the second test account only, which no other app on the computer uses: the
      keyring keeps one sign-in per address, whatever the app's key, so signing in with
      an address the owner's own app uses would replace its sign-in with one of the
      release key, which the development key cannot use. Never press "Remove account".
- [ ] The first release (`v0.1.0`), decided by the owner on 2026-11-30 to wait for the
      verification. Until then the README's link to the latest release finds none.
