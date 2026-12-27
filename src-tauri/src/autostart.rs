//! Start at login through an XDG autostart entry. The file itself is the
//! setting, so it always agrees with what the desktop shows.

use std::io;
use std::path::{Path, PathBuf};

const FILE: &str = "mechkeys-desktop.desktop";

pub fn is_enabled(config_dir: &Path) -> bool {
    entry(config_dir).exists()
}

pub fn set(config_dir: &Path, enabled: bool) -> io::Result<()> {
    let path = entry(config_dir);
    if enabled {
        let exe = std::env::current_exe()?;
        std::fs::create_dir_all(path.parent().expect("has parent"))?;
        std::fs::write(path, contents(&exe.to_string_lossy()))
    } else {
        match std::fs::remove_file(path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}

fn entry(config_dir: &Path) -> PathBuf {
    config_dir.join("autostart").join(FILE)
}

fn contents(exe: &str) -> String {
    // Quoting rules from the Desktop Entry specification.
    let mut quoted = String::new();
    for c in exe.chars() {
        match c {
            '"' | '`' | '$' => quoted.extend(['\\', '\\', c]),
            '\\' => quoted.push_str("\\\\\\\\"),
            '%' => quoted.push_str("%%"),
            c => quoted.push(c),
        }
    }
    format!(
        "[Desktop Entry]\nType=Application\nName=MechKeys\nComment=Mechanical keyboard sounds\nExec=\"{quoted}\" --background\nIcon=mechkeys-desktop\nTerminal=false\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggles_the_entry() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!is_enabled(dir.path()));
        set(dir.path(), false).unwrap();
        set(dir.path(), true).unwrap();
        assert!(is_enabled(dir.path()));
        set(dir.path(), false).unwrap();
        assert!(!is_enabled(dir.path()));
    }

    #[test]
    fn paths_with_spaces_stay_one_argument() {
        assert!(contents("/a b/50%/mk").contains("Exec=\"/a b/50%%/mk\" --background\n"));
    }
}
