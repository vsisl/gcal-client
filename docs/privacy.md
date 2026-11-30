# Privacy policy

*gcal-client, a desktop client for Google Calendar. Last changed: 30 November 2026.*

gcal-client is a program that runs on your own computer. It has no server of its own and
no account system. Its author never receives any of your data.

## What Google data the app accesses

You sign in to your Google accounts in your browser, on Google's own page. The app never
sees your password. For each account it then uses only what you allowed on that page:

| Permission | What the app reads and writes |
|---|---|
| Calendars and events (`calendar`) | Your calendar list and the calendars in it, and their events: titles, times, places, descriptions, guests and their answers, reminders, colours, video-meeting links. It writes the changes you make: events created, edited, moved and deleted, answers to invitations, guests invited, calendars added to your list or taken off. |
| Contacts (`contacts.readonly`) | The names, e-mail addresses and pictures of your contacts that match what you type, and the picture of a guest who is among your contacts. |
| Other contacts (`contacts.other.readonly`) | The names and e-mail addresses of people you have exchanged e-mails with but not saved as contacts, matching what you type. |
| Your organisation's directory (`directory.readonly`) | The names, e-mail addresses and pictures of colleagues in a company's or school's directory, matching what you type, and the picture of a guest who is a colleague. Never asked for at sign-in; only if you allow it in the settings. |
| Your profile picture (`userinfo.profile`) | The account's own profile picture. |

The contact, directory and profile permissions are optional: the app works without them,
and **Settings → Permissions…** shows what each account allows.

The app reads no aggregated or anonymised data about you, and makes none.

## How the app uses it

Only to show you your calendars and let you work with them, as Google Calendar's own
website does:

- **Calendars and events** are shown in the day, week, month, year and schedule views
  and the event's details, and changed when you change them.
- **Contacts, other contacts and the directory** give the suggestions under an event's
  guests field and in "Add a calendar" while you type a name, and the pictures shown by
  the guests of an event.
- **Profile pictures** are shown by each account in the side panel.

Your data is not used for anything else: not for advertising, not for profiling, not
sold, and not used to develop, improve or train any AI or machine-learning model. The
app shows it to you only; neither the app nor its author passes it to anyone (what
Google itself does with an event, such as showing it to its guests, is below).

## Who it is shared with

Nobody. The app talks to Google's servers and to nothing else; profile pictures, too, are
fetched from Google's own picture servers. It sends no statistics, no crash reports and
no update checks, and shares nothing with the author or with any third party.

What you put into an event goes to Google as part of that event, because you asked for
it, and Google then handles it as for any event made on its website: an event's guests
see it in their calendars, and if you choose to send them invitations or updates by
e-mail, Google e-mails them, also at other providers, who keep what they received.

## How it is protected

- Everything the app exchanges with Google travels encrypted (HTTPS), and the app talks
  to Google's own addresses only.
- You sign in on Google's page in your browser, with PKCE; the app never sees your
  password.
- Each account's sign-in (a token from Google) is kept in your system's keyring
  (for example GNOME Keyring or KWallet), which protects it with your login, and never
  in a plain file.
- The copy of your calendars (below) is a file in your home folder, protected by your
  system's file permissions like your other files. It is not encrypted.
- The app has no server: neither the app nor its author keeps a copy of your data
  anywhere but on your computer. (Google keeps your calendars, and an event's guests
  have their own copies of it, as described above.)

## What is kept, for how long, and how to delete it

- **A copy of your calendars and events**, in `~/.local/share/gcal-client/cache.db`, so
  that the app starts quickly and can show them without a connection, together with the
  app's settings. It is kept until you remove the account from the app, and kept up to
  date with Google meanwhile: what you delete at Google is deleted from the copy at the
  next sync. One exception: for a single occurrence of a repeating event that was
  deleted, the copy keeps a short note (the series it belonged to and when it was to
  take place, as Google reports it), so that it stays hidden; the note goes with the
  series, or with the account.
- **Each account's sign-in**, in the keyring, until you remove the account from the app.
  Taking back the app's access at Google makes the stored sign-in useless at once, but
  does not delete it from your computer: "Remove account" does.
- **Suggestions and pictures** from your contacts or directory, and your accounts'
  pictures, are never written to disk. Suggested names and addresses are shown while you
  type and forgotten. Pictures are kept in the app's memory while it runs, so that each
  is fetched once, and are gone when it is closed.
- **What you choose from the suggestions** is saved like what you type yourself: a guest's
  address becomes part of the event, and a calendar added under "Add a calendar" is
  saved by its address in your calendar list, at Google and so in the copy on your
  computer. The suggested name itself is not sent; Google may add the name it knows to
  the guest.

To delete your data:

- **Remove account** in the app deletes that account's sign-in from the keyring and its
  copy of your calendars from the computer.
- Deleting `~/.local/share/gcal-client` afterwards removes what is left: the settings
  and the cache's file. Remove the accounts first: the folder alone does not hold the
  sign-ins (they are in the keyring), and without it the app no longer knows which
  ones to delete.
- Your own sign-in key, if you made one, is in `~/.config/gcal-client/client.toml`.
- You can take back the app's access at any time in your Google Account, under
  "Third-party apps & services". The app can then no longer reach that account; remove
  the account in the app as well to delete its sign-in and its copy of your calendars.

## Limited Use

The app's use and transfer of information received from Google APIs adheres to the
[Google API Services User Data Policy](https://developers.google.com/terms/api-services-user-data-policy),
including the Limited Use requirements.

## Questions

Open an issue at <https://github.com/vsisl/gcal-client/issues>.
