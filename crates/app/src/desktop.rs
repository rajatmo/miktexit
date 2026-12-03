//! A menu entry for miktexit on a Linux desktop.
//!
//! An AppImage is one file the user keeps wherever they like, so nothing
//! puts it in the applications menu. `miktexit --install-desktop-entry`
//! does: it writes a desktop file that starts this very program, and the
//! icon beside it. `--remove-desktop-entry` takes both away again.

use std::path::PathBuf;

fn entry_file() -> Option<PathBuf> {
    crate::paths::data_home().map(|d| d.join("applications").join("miktexit.desktop"))
}

fn icon_file() -> Option<PathBuf> {
    crate::paths::data_home().map(|d| d.join("icons/hicolor/256x256/apps/miktexit.png"))
}

/// The program to start: the AppImage when running from one (the path
/// inside it is gone once it closes), otherwise this executable.
fn program() -> Result<PathBuf, String> {
    match std::env::var_os("APPIMAGE").filter(|v| !v.is_empty()) {
        Some(appimage) => Ok(PathBuf::from(appimage)),
        None => std::env::current_exe().map_err(|e| e.to_string()),
    }
}

/// The desktop file's text. `program` is quoted as the specification
/// asks, so a path with spaces works.
pub fn entry(program: &str) -> String {
    let quoted: String = program.chars().flat_map(|c| matches!(c, '"' | '`' | '$' | '\\').then_some('\\').into_iter().chain([c])).collect();
    format!(
        "[Desktop Entry]\nType=Application\nName=miktexit\nGenericName=Equation Editor\n\
         Comment=LaTeX equation editor\nExec=\"{quoted}\" %f\nIcon=miktexit\nTerminal=false\n\
         Categories=Education;Science;Math;\nKeywords=LaTeX;TeX;equation;formula;math;\n"
    )
}

fn write(file: &PathBuf, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(file, bytes).map_err(|e| format!("{}: {e}", file.display()))
}

/// Adds miktexit to the applications menu of this user.
pub fn install() -> Result<String, String> {
    let (entry_file, icon_file) = entry_file().zip(icon_file()).ok_or("no home folder to install into")?;
    let program = program()?;
    write(&entry_file, entry(&program.to_string_lossy()).as_bytes())?;
    write(&icon_file, crate::app::ICON_PNG)?;
    Ok(format!("Added {} for {}", entry_file.display(), program.display()))
}

/// Takes the menu entry and its icon away again.
pub fn remove() -> Result<String, String> {
    let mut gone = Vec::new();
    for file in [entry_file(), icon_file()].into_iter().flatten() {
        match std::fs::remove_file(&file) {
            Ok(()) => gone.push(file.display().to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{}: {e}", file.display())),
        }
    }
    Ok(if gone.is_empty() { "There was no menu entry to remove".into() } else { format!("Removed {}", gone.join(" and ")) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_entry_starts_the_program_with_a_dropped_file() {
        let text = entry("/home/me/My Apps/miktexit-0.1.0-x86_64.AppImage");
        assert!(text.starts_with("[Desktop Entry]\n"));
        assert!(text.contains("\nExec=\"/home/me/My Apps/miktexit-0.1.0-x86_64.AppImage\" %f\n"), "{text}");
        assert!(text.contains("\nIcon=miktexit\n"));
        // Characters the desktop specification treats specially are escaped.
        assert!(entry("/a\"b$c").contains("Exec=\"/a\\\"b\\$c\" %f"));
    }
}
