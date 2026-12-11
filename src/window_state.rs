use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct WindowConfig {
    pub width: f32,
    pub height: f32,
    pub maximized: bool,
    pub last_file: Option<PathBuf>,
    pub word_wrap: bool,
    pub reopen_last_file: bool,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            width: 980.0,
            height: 680.0,
            maximized: false,
            last_file: None,
            word_wrap: false,
            reopen_last_file: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionBackup {
    pub file_path: Option<PathBuf>,
    pub cursor_line: usize,
    pub cursor_col: usize,
    pub crlf: bool,
    pub modified: bool,
    pub text: String,
}

fn config_dir() -> Option<PathBuf> {
    let mut path = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)?;
    path.push("SuperLightCoder");
    Some(path)
}

pub fn load_window_state() -> WindowConfig {
    let mut config = WindowConfig::default();
    if let Some(mut path) = config_dir() {
        path.push("window_state.txt");
        if let Ok(content) = std::fs::read_to_string(&path) {
            for line in content.lines() {
                let parts: Vec<&str> = line.split('=').map(|s| s.trim()).collect();
                if parts.len() == 2 {
                    match parts[0] {
                        "width" => {
                            if let Ok(w) = parts[1].parse::<f32>() {
                                if w >= 550.0 {
                                    config.width = w;
                                }
                            }
                        }
                        "height" => {
                            if let Ok(h) = parts[1].parse::<f32>() {
                                if h >= 350.0 {
                                    config.height = h;
                                }
                            }
                        }
                        "maximized" => {
                            if let Ok(m) = parts[1].parse::<bool>() {
                                config.maximized = m;
                            }
                        }
                        "last_file" => {
                            if !parts[1].is_empty() {
                                let p = PathBuf::from(parts[1]);
                                if p.is_file() {
                                    config.last_file = Some(p);
                                }
                            }
                        }
                        "word_wrap" => {
                            if let Ok(b) = parts[1].parse::<bool>() {
                                config.word_wrap = b;
                            }
                        }
                        "reopen_last_file" => {
                            if let Ok(b) = parts[1].parse::<bool>() {
                                config.reopen_last_file = b;
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    config
}

pub fn save_window_state(config: &WindowConfig) {
    if let Some(dir) = config_dir() {
        let _ = std::fs::create_dir_all(&dir);
        let mut path = dir;
        path.push("window_state.txt");
        let mut content = format!(
            "width={}\nheight={}\nmaximized={}\nword_wrap={}\nreopen_last_file={}\n",
            config.width.round() as i32,
            config.height.round() as i32,
            config.maximized,
            config.word_wrap,
            config.reopen_last_file
        );
        if let Some(ref lf) = config.last_file {
            content.push_str(&format!("last_file={}\n", lf.to_string_lossy()));
        }
        let _ = std::fs::write(path, content);
    }
}

fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("temp");
    let tmp_path = path.with_file_name(format!("{}.tmp", file_name));
    std::fs::write(&tmp_path, data)?;
    std::fs::rename(&tmp_path, path)?;
    Ok(())
}

pub fn save_session_backup_to_dir(dir: &Path, backup: &SessionBackup) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;

    let text_path = dir.join("session_backup.txt");
    write_atomic(&text_path, backup.text.as_bytes())?;

    let mut meta = format!(
        "modified={}\ncursor_line={}\ncursor_col={}\ncrlf={}\n",
        backup.modified,
        backup.cursor_line.max(1),
        backup.cursor_col.max(1),
        backup.crlf
    );
    if let Some(ref fp) = backup.file_path {
        meta.push_str(&format!("file_path={}\n", fp.to_string_lossy()));
    }

    let meta_path = dir.join("session.txt");
    write_atomic(&meta_path, meta.as_bytes())?;
    Ok(())
}

pub fn load_session_backup_from_dir(dir: &Path) -> Option<SessionBackup> {
    let meta_path = dir.join("session.txt");
    let text_path = dir.join("session_backup.txt");

    let meta_content = std::fs::read_to_string(&meta_path).ok()?;
    let text = std::fs::read_to_string(&text_path).ok()?;

    let mut modified = false;
    let mut cursor_line = 1usize;
    let mut cursor_col = 1usize;
    let mut crlf = false;
    let mut file_path: Option<PathBuf> = None;

    for line in meta_content.lines() {
        if let Some((key, val)) = line.split_once('=') {
            let key = key.trim();
            let val = val.trim();
            match key {
                "modified" => {
                    if let Ok(b) = val.parse::<bool>() {
                        modified = b;
                    }
                }
                "cursor_line" => {
                    if let Ok(l) = val.parse::<usize>() {
                        cursor_line = l.max(1);
                    }
                }
                "cursor_col" => {
                    if let Ok(c) = val.parse::<usize>() {
                        cursor_col = c.max(1);
                    }
                }
                "crlf" => {
                    if let Ok(b) = val.parse::<bool>() {
                        crlf = b;
                    }
                }
                "file_path" => {
                    if !val.is_empty() {
                        file_path = Some(PathBuf::from(val));
                    }
                }
                _ => {}
            }
        }
    }

    if !modified {
        return None;
    }

    Some(SessionBackup {
        file_path,
        cursor_line,
        cursor_col,
        crlf,
        modified,
        text,
    })
}

pub fn clear_session_backup_in_dir(dir: &Path) {
    let _ = std::fs::remove_file(dir.join("session.txt"));
    let _ = std::fs::remove_file(dir.join("session_backup.txt"));
}

pub fn save_session_backup(backup: &SessionBackup) {
    if let Some(dir) = config_dir() {
        let _ = save_session_backup_to_dir(&dir, backup);
    }
}

pub fn load_session_backup() -> Option<SessionBackup> {
    let dir = config_dir()?;
    load_session_backup_from_dir(&dir)
}

pub fn clear_session_backup() {
    if let Some(dir) = config_dir() {
        clear_session_backup_in_dir(&dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("slc_test_{}_{}", name, nanos));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn window_config_default_reopen_last_file_is_true() {
        assert!(WindowConfig::default().reopen_last_file);
    }

    #[test]
    fn session_backup_roundtrip_with_file_path() {
        let dir = make_temp_dir("roundtrip_file");
        let backup = SessionBackup {
            file_path: Some(PathBuf::from(r"C:\Projetos\teste=1\arquivo.rs")),
            cursor_line: 12,
            cursor_col: 8,
            crlf: true,
            modified: true,
            text: "fn main() {\n    println!(\"olá, ação!\");\n}\n".to_string(),
        };

        save_session_backup_to_dir(&dir, &backup).unwrap();
        let loaded = load_session_backup_from_dir(&dir).expect("expected backup");
        assert_eq!(loaded, backup);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn session_backup_roundtrip_untitled() {
        let dir = make_temp_dir("roundtrip_untitled");
        let backup = SessionBackup {
            file_path: None,
            cursor_line: 3,
            cursor_col: 15,
            crlf: false,
            modified: true,
            text: "linha 1\nlinha 2\nsem título com acentuação".to_string(),
        };

        save_session_backup_to_dir(&dir, &backup).unwrap();
        let loaded = load_session_backup_from_dir(&dir).expect("expected backup");
        assert_eq!(loaded, backup);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn session_backup_clear_removes_files() {
        let dir = make_temp_dir("clear");
        let backup = SessionBackup {
            file_path: Some(PathBuf::from("notas.txt")),
            cursor_line: 1,
            cursor_col: 2,
            crlf: false,
            modified: true,
            text: "abc".to_string(),
        };

        save_session_backup_to_dir(&dir, &backup).unwrap();
        assert!(load_session_backup_from_dir(&dir).is_some());

        clear_session_backup_in_dir(&dir);
        assert!(load_session_backup_from_dir(&dir).is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn session_backup_overwrite_preserves_latest() {
        let dir = make_temp_dir("overwrite");
        let first = SessionBackup {
            file_path: Some(PathBuf::from("a.txt")),
            cursor_line: 1,
            cursor_col: 1,
            crlf: false,
            modified: true,
            text: "primeiro".to_string(),
        };
        let second = SessionBackup {
            file_path: None,
            cursor_line: 4,
            cursor_col: 9,
            crlf: true,
            modified: true,
            text: "segundo".to_string(),
        };

        save_session_backup_to_dir(&dir, &first).unwrap();
        save_session_backup_to_dir(&dir, &second).unwrap();
        let loaded = load_session_backup_from_dir(&dir).expect("expected latest backup");
        assert_eq!(loaded, second);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
