//! What's kept from one run to the next: a text file with a name and a value on each line.

use std::path::{Path, PathBuf};
use std::{env, fs, io};

/// Where this user's settings are kept, or `None` where the system doesn't say.
pub fn path() -> Option<PathBuf> {
    let home = |rest: &str| env::var_os("HOME").map(|home| Path::new(&home).join(rest));
    let folder = if cfg!(target_os = "macos") {
        home("Library/Application Support")
    } else if cfg!(windows) {
        env::var_os("APPDATA").map(PathBuf::from)
    } else {
        env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| home(".config"))
    };
    Some(folder?.join("sdr-waterfall").join("settings.txt"))
}

/// The settings in `path`, or none when there's no file yet.
pub fn load(path: &Path) -> io::Result<String> {
    match fs::read_to_string(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        read => read,
    }
}

/// Puts `text` in `path`. The file is replaced whole, so that a crash can't leave half of one.
pub fn save(path: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let new = path.with_extension("new");
    fs::write(&new, text)?;
    fs::rename(new, path)
}

/// Each line's name and value. What isn't a pair is left out.
pub fn pairs(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.lines().filter_map(|line| line.split_once(' '))
}
