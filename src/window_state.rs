use std::hash::{DefaultHasher, Hash, Hasher};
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

fn backups_dir(dir: &Path) -> PathBuf {
    dir.join("backups")
}

fn backup_meta_path(dir: &Path, id: &str) -> PathBuf {
    backups_dir(dir).join(format!("{}.meta", id))
}

fn backup_text_path(dir: &Path, id: &str) -> PathBuf {
    backups_dir(dir).join(format!("{}.txt", id))
}

fn backup_index_path(dir: &Path) -> PathBuf {
    backups_dir(dir).join("index.txt")
}

fn normalize_path_key(path: &Path) -> String {
    let resolved = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    #[cfg(windows)]
    {
        let mut s = resolved.to_string_lossy().replace('/', "\\").to_lowercase();
        if let Some(stripped) = s.strip_prefix(r"\\?\") {
            s = stripped.to_string();
        }
        s
    }
    #[cfg(not(windows))]
    {
        resolved.to_string_lossy().into_owned()
    }
}

pub fn backup_id_for_path(file_path: Option<&Path>) -> String {
    match file_path {
        Some(p) => {
            let key = normalize_path_key(p);
            let mut hasher = DefaultHasher::new();
            key.hash(&mut hasher);
            format!("doc_{:016x}", hasher.finish())
        }
        None => "untitled".to_string(),
    }
}

fn read_backup_pair(meta_path: &Path, text_path: &Path) -> Option<SessionBackup> {
    let meta_content = std::fs::read_to_string(meta_path).ok()?;
    let text = std::fs::read_to_string(text_path).ok()?;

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

fn write_backup_pair(meta_path: &Path, text_path: &Path, backup: &SessionBackup) -> std::io::Result<()> {
    write_atomic(text_path, backup.text.as_bytes())?;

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

    write_atomic(meta_path, meta.as_bytes())?;
    Ok(())
}

fn read_active_id(dir: &Path) -> Option<String> {
    let content = std::fs::read_to_string(backup_index_path(dir)).ok()?;
    for line in content.lines() {
        if let Some((key, val)) = line.split_once('=') {
            if key.trim() == "active_id" {
                let id = val.trim();
                if !id.is_empty() {
                    return Some(id.to_string());
                }
            }
        }
    }
    None
}

fn write_active_id(dir: &Path, id: &str) -> std::io::Result<()> {
    let bdir = backups_dir(dir);
    std::fs::create_dir_all(&bdir)?;
    let content = format!("active_id={}\n", id);
    write_atomic(&backup_index_path(dir), content.as_bytes())
}

pub fn migrate_legacy_backup_in_dir(dir: &Path) {
    let legacy_meta = dir.join("session.txt");
    let legacy_text = dir.join("session_backup.txt");
    if !legacy_meta.exists() && !legacy_text.exists() {
        return;
    }

    if let Some(backup) = read_backup_pair(&legacy_meta, &legacy_text) {
        let bdir = backups_dir(dir);
        if std::fs::create_dir_all(&bdir).is_ok() {
            let id = backup_id_for_path(backup.file_path.as_deref());
            let meta_p = backup_meta_path(dir, &id);
            let text_p = backup_text_path(dir, &id);
            if !meta_p.exists() {
                let _ = write_backup_pair(&meta_p, &text_p, &backup);
            }
            if read_active_id(dir).is_none() {
                let _ = write_active_id(dir, &id);
            }
        }
    }

    let _ = std::fs::remove_file(&legacy_meta);
    let _ = std::fs::remove_file(&legacy_text);
}

fn list_backups_in_dir(dir: &Path) -> Vec<(String, SessionBackup)> {
    migrate_legacy_backup_in_dir(dir);
    let bdir = backups_dir(dir);
    let Ok(entries) = std::fs::read_dir(&bdir) else {
        return Vec::new();
    };

    let mut result = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("meta") {
            continue;
        }
        let Some(id) = path.file_stem().and_then(|s| s.to_str()).map(|s| s.to_string()) else {
            continue;
        };
        let text_p = backup_text_path(dir, &id);
        if let Some(backup) = read_backup_pair(&path, &text_p) {
            result.push((id, backup));
        }
    }
    result
}

pub fn save_session_backup_to_dir(dir: &Path, backup: &SessionBackup) -> std::io::Result<()> {
    migrate_legacy_backup_in_dir(dir);
    let bdir = backups_dir(dir);
    std::fs::create_dir_all(&bdir)?;

    let id = backup_id_for_path(backup.file_path.as_deref());
    let meta_path = backup_meta_path(dir, &id);
    let text_path = backup_text_path(dir, &id);
    write_backup_pair(&meta_path, &text_path, backup)?;
    write_active_id(dir, &id)?;
    Ok(())
}

pub fn load_session_backup_for_path_in_dir(dir: &Path, file_path: &Path) -> Option<SessionBackup> {
    migrate_legacy_backup_in_dir(dir);
    let id = backup_id_for_path(Some(file_path));
    read_backup_pair(&backup_meta_path(dir, &id), &backup_text_path(dir, &id))
}

pub fn load_session_backup_from_dir(dir: &Path) -> Option<SessionBackup> {
    migrate_legacy_backup_in_dir(dir);
    if let Some(active_id) = read_active_id(dir) {
        if let Some(backup) = read_backup_pair(
            &backup_meta_path(dir, &active_id),
            &backup_text_path(dir, &active_id),
        ) {
            return Some(backup);
        }
    }

    let mut backups = list_backups_in_dir(dir);
    if backups.is_empty() {
        return None;
    }
    backups.sort_by_key(|(id, _)| {
        std::fs::metadata(backup_meta_path(dir, id))
            .and_then(|m| m.modified())
            .unwrap_or(std::time::UNIX_EPOCH)
    });
    backups.pop().map(|(_, b)| b)
}

pub fn count_other_session_backups_in_dir(dir: &Path, current_path: Option<&Path>) -> usize {
    let current_id = backup_id_for_path(current_path);
    list_backups_in_dir(dir)
        .into_iter()
        .filter(|(id, _)| id != &current_id)
        .count()
}

pub fn clear_session_backup_for_path_in_dir(dir: &Path, file_path: Option<&Path>) {
    migrate_legacy_backup_in_dir(dir);
    let id = backup_id_for_path(file_path);
    let _ = std::fs::remove_file(backup_meta_path(dir, &id));
    let _ = std::fs::remove_file(backup_text_path(dir, &id));
    if read_active_id(dir).as_deref() == Some(id.as_str()) {
        let _ = std::fs::remove_file(backup_index_path(dir));
    }
}

pub fn clear_session_backup_in_dir(dir: &Path) {
    let _ = std::fs::remove_file(dir.join("session.txt"));
    let _ = std::fs::remove_file(dir.join("session_backup.txt"));
    let _ = std::fs::remove_dir_all(backups_dir(dir));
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

pub fn load_session_backup_for_path(file_path: &Path) -> Option<SessionBackup> {
    let dir = config_dir()?;
    load_session_backup_for_path_in_dir(&dir, file_path)
}

pub fn count_other_session_backups(current_path: Option<&Path>) -> usize {
    let Some(dir) = config_dir() else {
        return 0;
    };
    count_other_session_backups_in_dir(&dir, current_path)
}

pub fn clear_session_backup_for_path(file_path: Option<&Path>) {
    if let Some(dir) = config_dir() {
        clear_session_backup_for_path_in_dir(&dir, file_path);
    }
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

    #[test]
    fn two_files_backups_do_not_overwrite_each_other() {
        let dir = make_temp_dir("two_files");
        let path_a = PathBuf::from(r"C:\Projetos\arquivo_a.rs");
        let path_b = PathBuf::from(r"C:\Projetos\arquivo_b.rs");

        let backup_a = SessionBackup {
            file_path: Some(path_a.clone()),
            cursor_line: 2,
            cursor_col: 5,
            crlf: false,
            modified: true,
            text: "conteúdo do arquivo A com acentuação".to_string(),
        };
        let backup_b = SessionBackup {
            file_path: Some(path_b.clone()),
            cursor_line: 10,
            cursor_col: 3,
            crlf: true,
            modified: true,
            text: "conteúdo do arquivo B".to_string(),
        };

        save_session_backup_to_dir(&dir, &backup_a).unwrap();
        save_session_backup_to_dir(&dir, &backup_b).unwrap();

        assert_eq!(
            load_session_backup_for_path_in_dir(&dir, &path_a).as_ref(),
            Some(&backup_a)
        );
        assert_eq!(
            load_session_backup_for_path_in_dir(&dir, &path_b).as_ref(),
            Some(&backup_b)
        );
        assert_eq!(load_session_backup_from_dir(&dir).as_ref(), Some(&backup_b));
        assert_eq!(
            count_other_session_backups_in_dir(&dir, Some(&path_b)),
            1
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clear_single_backup_preserves_other() {
        let dir = make_temp_dir("clear_single");
        let path_a = PathBuf::from(r"C:\Projetos\a.txt");
        let path_b = PathBuf::from(r"C:\Projetos\b.txt");

        let backup_a = SessionBackup {
            file_path: Some(path_a.clone()),
            cursor_line: 1,
            cursor_col: 1,
            crlf: false,
            modified: true,
            text: "texto A".to_string(),
        };
        let backup_b = SessionBackup {
            file_path: Some(path_b.clone()),
            cursor_line: 1,
            cursor_col: 1,
            crlf: false,
            modified: true,
            text: "texto B".to_string(),
        };

        save_session_backup_to_dir(&dir, &backup_a).unwrap();
        save_session_backup_to_dir(&dir, &backup_b).unwrap();

        clear_session_backup_for_path_in_dir(&dir, Some(&path_b));

        assert!(load_session_backup_for_path_in_dir(&dir, &path_b).is_none());
        assert_eq!(
            load_session_backup_for_path_in_dir(&dir, &path_a).as_ref(),
            Some(&backup_a)
        );
        // Active index was cleared with B, so fallback loads remaining backup A
        assert_eq!(load_session_backup_from_dir(&dir).as_ref(), Some(&backup_a));
        assert_eq!(
            count_other_session_backups_in_dir(&dir, Some(&path_a)),
            0
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn file_and_untitled_backups_coexist() {
        let dir = make_temp_dir("file_and_untitled");
        let path_a = PathBuf::from(r"C:\Projetos\nota.md");

        let untitled = SessionBackup {
            file_path: None,
            cursor_line: 1,
            cursor_col: 4,
            crlf: false,
            modified: true,
            text: "rascunho sem título".to_string(),
        };
        let file_a = SessionBackup {
            file_path: Some(path_a.clone()),
            cursor_line: 3,
            cursor_col: 2,
            crlf: true,
            modified: true,
            text: "arquivo salvo parcialmente".to_string(),
        };

        save_session_backup_to_dir(&dir, &untitled).unwrap();
        save_session_backup_to_dir(&dir, &file_a).unwrap();

        assert_eq!(
            load_session_backup_for_path_in_dir(&dir, &path_a).as_ref(),
            Some(&file_a)
        );
        assert_eq!(count_other_session_backups_in_dir(&dir, Some(&path_a)), 1);

        clear_session_backup_for_path_in_dir(&dir, None);
        assert_eq!(count_other_session_backups_in_dir(&dir, Some(&path_a)), 0);
        assert_eq!(
            load_session_backup_for_path_in_dir(&dir, &path_a).as_ref(),
            Some(&file_a)
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn migrates_legacy_single_slot_backup() {
        let dir = make_temp_dir("migrate_legacy");
        let legacy_path = PathBuf::from(r"C:\Projetos\legado.txt");

        std::fs::write(dir.join("session_backup.txt"), "conteúdo legado UTF-8").unwrap();
        std::fs::write(
            dir.join("session.txt"),
            format!(
                "modified=true\ncursor_line=5\ncursor_col=2\ncrlf=true\nfile_path={}\n",
                legacy_path.to_string_lossy()
            ),
        )
        .unwrap();

        let loaded = load_session_backup_for_path_in_dir(&dir, &legacy_path)
            .expect("expected migrated backup");
        assert_eq!(loaded.text, "conteúdo legado UTF-8");
        assert_eq!(loaded.cursor_line, 5);
        assert_eq!(loaded.cursor_col, 2);
        assert!(loaded.crlf);
        assert_eq!(loaded.file_path.as_ref(), Some(&legacy_path));

        assert!(!dir.join("session.txt").exists());
        assert!(!dir.join("session_backup.txt").exists());
        assert_eq!(load_session_backup_from_dir(&dir).as_ref(), Some(&loaded));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
