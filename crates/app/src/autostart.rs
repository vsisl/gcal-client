//! Starting the app at login: an entry in the desktop's autostart folder
//! (`~/.config/autostart`, the XDG way) that starts it with only its tray icon.
//!
//! In a Flatpak that folder is the sandbox's own, which the desktop never reads, so the
//! Background portal is asked to write the entry instead.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::gui::APP_ID;

fn entry_path() -> Result<PathBuf> {
    let config = dirs::config_dir().context("no configuration folder on this system")?;
    Ok(config.join("autostart").join(format!("{APP_ID}.desktop")))
}

/// The program to start: the AppImage file itself when the app runs from one (the
/// path of the running program is then inside a mount that changes every time).
fn program() -> Result<PathBuf> {
    match std::env::var_os("APPIMAGE") {
        Some(image) if !image.is_empty() => Ok(PathBuf::from(image)),
        _ => std::env::current_exe().context("the app's own file cannot be found"),
    }
}

/// The autostart entry for `program`. The path is quoted as the desktop entry
/// specification asks, so that spaces and other characters in it do no harm; a `%`
/// is doubled (it would start a field code), and a path with a line break or other
/// control character, which could add lines to the entry, is refused.
fn entry(program: &Path) -> Result<String> {
    let path = program
        .to_str()
        .context("the app's path is not valid text, so it cannot start at login")?;
    if path.chars().any(char::is_control) {
        anyhow::bail!("the app's path holds a control character, so it cannot start at login");
    }
    let mut quoted = String::from("\"");
    for c in path.chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            quoted.push('\\');
        }
        if c == '%' {
            quoted.push('%');
        }
        quoted.push(c);
    }
    quoted.push('"');
    // In a desktop file a backslash in a value must itself be escaped once more.
    let exec = quoted.replace('\\', "\\\\");
    Ok(format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=gcal-client\n\
         Comment=Calendar notifications\n\
         Exec={exec} --hidden\n\
         Icon={APP_ID}\n\
         Terminal=false\n\
         X-GNOME-Autostart-enabled=true\n"
    ))
}

/// Whether the app runs as a Flatpak: the sandbox puts this file at its root.
fn in_flatpak() -> bool {
    Path::new("/.flatpak-info").exists()
}

/// Where a Flatpak remembers its choice: the portal cannot be asked later whether the
/// entry it wrote is still there.
fn choice_path() -> Result<PathBuf> {
    let config = dirs::config_dir().context("no configuration folder on this system")?;
    Ok(config.join("gcal-client").join("start-at-login"))
}

/// Whether the app is set to start at login.
pub fn enabled() -> bool {
    let path = if in_flatpak() {
        choice_path()
    } else {
        entry_path()
    };
    path.is_ok_and(|path| path.exists())
}

/// Sets the app to start at login, or not. It may wait for the user: the desktop can
/// ask whether to allow it, so call it away from the window's thread.
pub fn set(on: bool) -> Result<()> {
    if in_flatpak() {
        set_through_portal(on)
    } else {
        set_entry(on)
    }
}

fn set_through_portal(on: bool) -> Result<()> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let granted = runtime
        .block_on(async {
            use ashpd::desktop::background::{BackgroundProxy, BackgroundRequestOptions};
            // A connection of its own, which ends with this runtime. ashpd otherwise
            // keeps one connection for the whole process, which the keyring (oo7) uses
            // too; made on this short-lived runtime, it would stop working when the
            // runtime ends, and a later sign-in could not reach the keyring.
            let connection = zbus::Connection::session().await?;
            let portal = BackgroundProxy::with_connection(connection).await?;
            let options = BackgroundRequestOptions::default()
                .set_reason("To show calendar reminders after you log in")
                .set_auto_start(on)
                .set_command(["gcal-client", "--hidden"]);
            let answer = portal.request_background(None, options).await?.response()?;
            anyhow::Ok(answer.auto_start())
        })
        .context("the desktop did not allow it, or could not be asked")?;
    check_answer(on, granted)?;
    remember(&choice_path()?, on)
}

/// Changes of the setting, done one at a time in the order they were asked for. Each is
/// done away from the window's thread, since the desktop may ask the user first; done
/// each on a thread of its own, a quick "off" could finish before a slow "on" and the
/// app would start at login although the last choice was "off".
pub struct Requests {
    queue: std::sync::mpsc::Sender<(bool, tokio::sync::oneshot::Sender<Result<()>>)>,
}

impl Requests {
    /// Starts the thread that does the changes with `set` (`autostart::set` in the app).
    pub fn start(set: impl Fn(bool) -> Result<()> + Send + 'static) -> Self {
        let (queue, requests) =
            std::sync::mpsc::channel::<(bool, tokio::sync::oneshot::Sender<Result<()>>)>();
        std::thread::spawn(move || {
            for (on, answer) in requests {
                let _ = answer.send(set(on));
            }
        });
        Self { queue }
    }

    /// Asks for a change. The answer comes once it and every change before it are done.
    pub fn ask(&self, on: bool) -> tokio::sync::oneshot::Receiver<Result<()>> {
        let (answer, answered) = tokio::sync::oneshot::channel();
        // The thread ends only with the app; if it is gone, the dropped sender makes
        // the receiver report that.
        let _ = self.queue.send((on, answer));
        answered
    }
}

/// The portal answers with what it did, which may be less than was asked for.
fn check_answer(asked: bool, granted: bool) -> Result<()> {
    if asked && !granted {
        anyhow::bail!(
            "the desktop did not allow it; you can allow it in the system settings for apps"
        );
    }
    Ok(())
}

fn remember(path: &Path, on: bool) -> Result<()> {
    if on {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(path, "")?;
    } else if path.exists() {
        std::fs::remove_file(path)?;
    }
    Ok(())
}

fn set_entry(on: bool) -> Result<()> {
    let path = entry_path()?;
    if on {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        // Written to a new file beside it and moved into place: a link left at the
        // entry's name is replaced, not followed.
        let text = entry(&program()?)?;
        let temporary = path.with_extension(format!("desktop.{}.new", std::process::id()));
        {
            use std::io::Write;
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)?;
            file.write_all(text.as_bytes())?;
        }
        if let Err(error) = std::fs::rename(&temporary, &path) {
            let _ = std::fs::remove_file(&temporary);
            return Err(error.into());
        }
    } else if path.exists() {
        std::fs::remove_file(&path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_entry_starts_the_app_hidden_with_its_path_quoted() {
        let text = entry(Path::new(
            "/home/a b/Apps/gcal-client-0.2.0-x86_64.AppImage",
        ))
        .unwrap();
        assert!(
            text.contains("Exec=\"/home/a b/Apps/gcal-client-0.2.0-x86_64.AppImage\" --hidden\n")
        );
        assert!(text.starts_with("[Desktop Entry]\nType=Application\n"));
        let odd = entry(Path::new("/x/$a\"b")).unwrap();
        assert!(odd.contains("Exec=\"/x/\\\\$a\\\\\"b\" --hidden"), "{odd}");
        let percent = entry(Path::new("/x/100%u")).unwrap();
        assert!(percent.contains("Exec=\"/x/100%%u\" --hidden"), "{percent}");
        assert!(entry(Path::new("/x/a\nHidden=true")).is_err());
    }

    #[test]
    fn a_refusal_by_the_portal_is_an_error_only_when_starting_at_login_was_asked_for() {
        assert!(check_answer(true, true).is_ok());
        assert!(check_answer(true, false).is_err());
        assert!(check_answer(false, false).is_ok());
        assert!(check_answer(false, true).is_ok());
    }

    #[test]
    fn changes_are_done_in_the_order_they_were_asked_for() {
        use std::sync::{Arc, Mutex};
        let done = Arc::new(Mutex::new(Vec::new()));
        let requests = Requests::start({
            let done = done.clone();
            move |on| {
                // The first change ("on") is the slow one, as when the desktop asks.
                if on {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
                done.lock().unwrap().push(on);
                Ok(())
            }
        });
        let first = requests.ask(true);
        let second = requests.ask(false);
        assert!(second.blocking_recv().unwrap().is_ok());
        assert!(first.blocking_recv().unwrap().is_ok());
        assert_eq!(*done.lock().unwrap(), [true, false]);
    }

    #[test]
    fn the_choice_is_remembered_and_forgotten() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("gcal-client").join("start-at-login");
        remember(&path, true).unwrap();
        assert!(path.exists());
        remember(&path, true).unwrap();
        remember(&path, false).unwrap();
        assert!(!path.exists());
        remember(&path, false).unwrap();
    }
}
