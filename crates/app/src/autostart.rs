//! Starting the app at login: an entry in the desktop's autostart folder
//! (`~/.config/autostart`, the XDG way) that starts it with only its tray icon.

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

/// Whether the app is set to start at login.
pub fn enabled() -> bool {
    entry_path().is_ok_and(|path| path.exists())
}

/// Sets the app to start at login, or not.
pub fn set(on: bool) -> Result<()> {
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
}
