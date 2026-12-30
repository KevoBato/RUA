//! The emulators' Qt-style ini files (`qt-config.ini`): read, change keys in
//! place, write back atomically, keeping the file's line endings.

use std::fs;
use std::path::Path;

pub struct Ini {
    lines: Vec<String>,
    newline: &'static str,
    /// The file isn't UTF-8: each byte is kept as one character, so it goes
    /// back exactly as it was.
    bytes: bool,
}

impl Ini {
    /// A missing file is an empty one. Any other failure is an error: saving
    /// over a file that couldn't be read would wipe the player's settings.
    pub fn load(path: &Path) -> std::io::Result<Ini> {
        let raw = match fs::read(path) {
            Ok(raw) => raw,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(e),
        };
        let (text, bytes) = match String::from_utf8(raw) {
            Ok(text) => (text, false),
            Err(e) => (e.as_bytes().iter().map(|&b| b as char).collect(), true),
        };
        let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
        Ok(Ini { lines: text.lines().map(str::to_string).collect(), newline, bytes })
    }

    /// The lines of `[section]` (start of its first key, end), adding the
    /// section at the end if it isn't there.
    fn section(&mut self, section: &str) -> (usize, usize) {
        let header = format!("[{section}]");
        let start = match self.lines.iter().position(|l| l.trim().eq_ignore_ascii_case(&header)) {
            Some(i) => i,
            None => {
                if self.lines.last().is_some_and(|l| !l.trim().is_empty()) {
                    self.lines.push(String::new());
                }
                self.lines.push(header);
                self.lines.len() - 1
            }
        };
        let end = self.lines[start + 1..]
            .iter()
            .position(|l| l.trim_start().starts_with('['))
            .map_or(self.lines.len(), |i| start + 1 + i);
        (start + 1, end)
    }

    fn key_of(line: &str) -> Option<&str> {
        line.split_once('=').map(|(k, _)| k.trim())
    }

    pub fn get(&mut self, section: &str, key: &str) -> Option<String> {
        let (a, b) = self.section(section);
        self.lines[a..b]
            .iter()
            .find(|l| Self::key_of(l) == Some(key))
            .and_then(|l| l.split_once('=').map(|(_, v)| v.to_string()))
    }

    /// Every value of a key that can be there more than once.
    #[cfg(test)]
    pub fn all(&mut self, section: &str, key: &str) -> Vec<String> {
        let (a, b) = self.section(section);
        self.lines[a..b]
            .iter()
            .filter(|l| Self::key_of(l) == Some(key))
            .filter_map(|l| l.split_once('=').map(|(_, v)| v.trim().to_string()))
            .collect()
    }

    /// The keys of `[section]`, in order.
    pub fn keys(&mut self, section: &str) -> Vec<String> {
        let (a, b) = self.section(section);
        self.lines[a..b].iter().filter_map(|l| Self::key_of(l).map(str::to_string)).collect()
    }

    pub fn set(&mut self, section: &str, key: &str, value: &str) {
        let (a, b) = self.section(section);
        if let Some(i) = (a..b).find(|&i| Self::key_of(&self.lines[i]) == Some(key)) {
            self.lines[i] = format!("{key}={value}");
            return;
        }
        self.add(section, key, value);
    }

    /// Adds a line for `key`, next to any it already has.
    pub fn add(&mut self, section: &str, key: &str, value: &str) {
        let (a, b) = self.section(section);
        let mut at = b;
        while at > a && self.lines[at - 1].trim().is_empty() {
            at -= 1;
        }
        self.lines.insert(at, format!("{key}={value}"));
    }

    /// Removes the keys of `[section]` that `drop` picks.
    pub fn remove_where(&mut self, section: &str, drop: impl Fn(&str) -> bool) {
        let (a, b) = self.section(section);
        let kept: Vec<String> = self.lines.drain(a..b).filter(|l| !Self::key_of(l).is_some_and(&drop)).collect();
        for (i, l) in kept.into_iter().enumerate() {
            self.lines.insert(a + i, l);
        }
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("rua-tmp");
        let text = self.lines.join(self.newline) + self.newline;
        let raw = if self.bytes { text.chars().map(|c| u8::try_from(c).unwrap_or(b'?')).collect() } else { text.into_bytes() };
        fs::write(&tmp, raw)?;
        fs::rename(&tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_keys_in_place() {
        let d = std::env::temp_dir().join(format!("rua-ini-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let f = d.join("qt-config.ini");
        fs::write(&f, "[Controls]\r\nplayer_0_button_a=x\r\nplayer_1_button_a=y\r\nvibration=1\r\n\r\n[UI]\r\nfoo=1\r\n").unwrap();
        let mut ini = Ini::load(&f).unwrap();
        ini.remove_where("Controls", |k| k.starts_with("player_"));
        ini.set("Controls", "player_0_button_a", "\"engine:sdl\"");
        ini.set("UI", "foo", "2");
        ini.set("Renderer", "use_vsync", "1");
        assert_eq!(ini.get("Controls", "vibration").as_deref(), Some("1"));
        ini.save(&f).unwrap();
        let text = fs::read_to_string(&f).unwrap();
        assert_eq!(
            text,
            "[Controls]\r\nvibration=1\r\nplayer_0_button_a=\"engine:sdl\"\r\n\r\n[UI]\r\nfoo=2\r\n\r\n[Renderer]\r\nuse_vsync=1\r\n"
        );
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn keeps_a_file_that_isnt_utf8() {
        let d = std::env::temp_dir().join(format!("rua-ini-bytes-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let f = d.join("qt-config.ini");
        fs::write(&f, b"[UI]\npath=C:/Pok\xe9mon\nkeep=1\n").unwrap();
        let mut ini = Ini::load(&f).unwrap();
        ini.set("UI", "keep", "2");
        ini.save(&f).unwrap();
        assert_eq!(fs::read(&f).unwrap(), b"[UI]\npath=C:/Pok\xe9mon\nkeep=2\n");
        // A folder in its place can't be read: an error, not an empty file
        assert!(Ini::load(&d).is_err());
        fs::remove_dir_all(&d).ok();
    }
}
