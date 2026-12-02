use crate::config::AppSettings;
use crate::paths::AppDirectories;
use crate::postgres::hidden_command;
use chrono::{DateTime, Local, Utc};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

const BACKUP_FORMAT_VERSION: u32 = 1;
const MANIFEST_ENTRY: &str = "manifest.json";
const DB_DUMP_ENTRY: &str = "database.dump";
const UPLOADS_PREFIX: &str = "uploads/";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupManifest {
    pub format_version: u32,
    pub app_name: String,
    pub created_at_iso: String,
    pub db_name: String,
    pub upload_file_count: usize,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupEntry {
    pub file_name: String,
    pub file_path: String,
    pub size_bytes: u64,
    pub created_at_iso: String,
    pub upload_file_count: usize,
    pub note: Option<String>,
    pub is_pre_restore_snapshot: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupListResponse {
    pub backups_dir: String,
    pub backups: Vec<BackupEntry>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreResult {
    pub restored_from: String,
    pub safety_backup_file: String,
    pub restored_uploads_count: usize,
    pub backend_url: String,
}

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(parent: &Path, label: &str) -> Result<Self, String> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = parent.join(format!(".tmp-{label}-{nanos}"));
        fs::create_dir_all(&dir)
            .map_err(|e| format!("Failed to create temporary working folder: {e}"))?;
        Ok(Self(dir))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn sanitize_backup_filename(name: &str) -> Result<String, String> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
        || trimmed.contains(':')
        || trimmed.contains('\0')
    {
        return Err("Invalid backup file name.".to_string());
    }
    if !trimmed.to_ascii_lowercase().ends_with(".zip") {
        return Err("Backup files must use the .zip extension.".to_string());
    }
    Ok(trimmed.to_string())
}

fn validate_archive_relative_path(raw: &str) -> Result<PathBuf, String> {
    if raw.contains('\\') || raw.contains(':') || raw.contains('\0') {
        return Err(format!("Unsafe archive entry path: {raw}"));
    }
    let path = Path::new(raw);
    let mut clean = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Normal(part) => clean.push(part),
            Component::CurDir => {}
            _ => return Err(format!("Unsafe archive entry path: {raw}")),
        }
    }
    if clean.as_os_str().is_empty() {
        return Err(format!("Empty archive entry path: {raw}"));
    }
    Ok(clean)
}

fn read_manifest_from_zip(path: &Path) -> Result<BackupManifest, String> {
    let file = File::open(path)
        .map_err(|e| format!("Could not open backup archive {}: {e}", path.display()))?;
    let mut archive = ZipArchive::new(file)
        .map_err(|e| format!("Invalid ZIP backup archive {}: {e}", path.display()))?;
    let mut entry = archive
        .by_name(MANIFEST_ENTRY)
        .map_err(|_| "Backup archive is missing manifest.json.".to_string())?;
    let mut raw = String::new();
    entry
        .read_to_string(&mut raw)
        .map_err(|e| format!("Failed to read manifest.json from backup: {e}"))?;
    let manifest: BackupManifest = serde_json::from_str(&raw)
        .map_err(|e| format!("Invalid backup manifest.json format: {e}"))?;
    if manifest.format_version != BACKUP_FORMAT_VERSION {
        return Err(format!(
            "Unsupported backup format version: {}",
            manifest.format_version
        ));
    }
    Ok(manifest)
}

pub fn list_backups(backups_dir: &Path) -> Result<BackupListResponse, String> {
    fs::create_dir_all(backups_dir)
        .map_err(|e| format!("Failed to access backups directory {}: {e}", backups_dir.display()))?;

    let mut entries = Vec::new();
    let read_dir = fs::read_dir(backups_dir)
        .map_err(|e| format!("Failed to read backups directory: {e}"))?;

    for item in read_dir.flatten() {
        let path = item.path();
        if !path.is_file() {
            continue;
        }
        let Some(file_name) = path.file_name().and_then(|n| n.to_str()).map(String::from) else {
            continue;
        };
        if !file_name.to_ascii_lowercase().ends_with(".zip") {
            continue;
        }

        let meta = match item.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        let fallback_iso = meta
            .modified()
            .ok()
            .map(|t| DateTime::<Utc>::from(t).to_rfc3339())
            .unwrap_or_else(|| Utc::now().to_rfc3339());

        let manifest = read_manifest_from_zip(&path).ok();
        let created_at_iso = manifest
            .as_ref()
            .map(|m| m.created_at_iso.clone())
            .unwrap_or(fallback_iso);

        entries.push(BackupEntry {
            is_pre_restore_snapshot: file_name.starts_with("pre-restore-"),
            file_name,
            file_path: path.to_string_lossy().to_string(),
            size_bytes: meta.len(),
            created_at_iso,
            upload_file_count: manifest.as_ref().map(|m| m.upload_file_count).unwrap_or(0),
            note: manifest.and_then(|m| m.note),
        });
    }

    entries.sort_by(|a, b| b.created_at_iso.cmp(&a.created_at_iso).then_with(|| b.file_name.cmp(&a.file_name)));

    Ok(BackupListResponse {
        backups_dir: backups_dir.to_string_lossy().to_string(),
        backups: entries,
    })
}

fn collect_files_recursive(base: &Path, current: &Path, out: &mut Vec<(String, PathBuf)>) -> Result<(), String> {
    if !current.is_dir() {
        return Ok(());
    }
    let items = fs::read_dir(current)
        .map_err(|e| format!("Failed to scan directory {}: {e}", current.display()))?;
    for item in items.flatten() {
        let path = item.path();
        if path.is_dir() {
            collect_files_recursive(base, &path, out)?;
        } else if path.is_file() {
            let rel = path
                .strip_prefix(base)
                .map_err(|e| format!("Failed to compute relative upload path: {e}"))?;
            let rel_slash = rel
                .components()
                .filter_map(|c| match c {
                    Component::Normal(s) => Some(s.to_string_lossy().to_string()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join("/");
            if !rel_slash.is_empty() {
                out.push((rel_slash, path));
            }
        }
    }
    Ok(())
}

fn unique_backup_path(backups_dir: &Path, prefix: &str) -> (String, PathBuf) {
    let stamp = Local::now().format("%Y%m%d-%H%M%S").to_string();
    let mut counter = 0usize;
    loop {
        let name = if counter == 0 {
            format!("{prefix}-{stamp}.zip")
        } else {
            format!("{prefix}-{stamp}-{counter}.zip")
        };
        let path = backups_dir.join(&name);
        if !path.exists() {
            return (name, path);
        }
        counter += 1;
    }
}

pub fn create_backup(
    pg_bin_dir: &Path,
    pg_port: u16,
    dirs: &AppDirectories,
    settings: &AppSettings,
    note: Option<String>,
    prefix: &str,
) -> Result<BackupEntry, String> {
    fs::create_dir_all(&dirs.backups)
        .map_err(|e| format!("Failed to prepare backups directory: {e}"))?;

    let temp_guard = TempDirGuard::new(&dirs.backups, "create")?;
    let dump_path = temp_guard.path().join(DB_DUMP_ENTRY);

    let pg_dump = pg_bin_dir.join("pg_dump.exe");
    let output = hidden_command(&pg_dump)
        .env("PGPASSWORD", &settings.db_password)
        .arg("-h")
        .arg("127.0.0.1")
        .arg("-p")
        .arg(pg_port.to_string())
        .arg("-U")
        .arg(&settings.db_user)
        .arg("-F")
        .arg("c")
        .arg("-Z")
        .arg("6")
        .arg("-f")
        .arg(&dump_path)
        .arg(&settings.db_name)
        .output()
        .map_err(|e| format!("Failed to launch pg_dump.exe: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(format!("Database backup failed (pg_dump): {stderr}"));
    }

    let mut upload_files = Vec::new();
    collect_files_recursive(&dirs.uploads, &dirs.uploads, &mut upload_files)?;
    upload_files.sort_by(|a, b| a.0.cmp(&b.0));

    let clean_note = note.and_then(|n| {
        let t = n.trim().to_string();
        if t.is_empty() { None } else { Some(t) }
    });
    let created_at_iso = Utc::now().to_rfc3339();
    let manifest = BackupManifest {
        format_version: BACKUP_FORMAT_VERSION,
        app_name: "Roopam Bag Mall".to_string(),
        created_at_iso: created_at_iso.clone(),
        db_name: settings.db_name.clone(),
        upload_file_count: upload_files.len(),
        note: clean_note.clone(),
    };

    let (file_name, final_path) = unique_backup_path(&dirs.backups, prefix);
    let tmp_zip_path = temp_guard.path().join("archive.zip");
    {
        let zip_file = File::create(&tmp_zip_path)
            .map_err(|e| format!("Failed to create backup zip file: {e}"))?;
        let mut writer = ZipWriter::new(zip_file);

        let manifest_json = serde_json::to_string_pretty(&manifest)
            .map_err(|e| format!("Failed to serialize backup manifest: {e}"))?;
        let text_opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        let stored_opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);

        writer
            .start_file(MANIFEST_ENTRY, text_opts)
            .map_err(|e| format!("Failed writing manifest to zip: {e}"))?;
        writer
            .write_all(manifest_json.as_bytes())
            .map_err(|e| format!("Failed writing manifest bytes: {e}"))?;

        writer
            .start_file(DB_DUMP_ENTRY, stored_opts)
            .map_err(|e| format!("Failed writing database dump to zip: {e}"))?;
        let mut dump_reader = File::open(&dump_path)
            .map_err(|e| format!("Failed reading database dump file: {e}"))?;
        io::copy(&mut dump_reader, &mut writer)
            .map_err(|e| format!("Failed copying database dump into backup archive: {e}"))?;

        for (rel_slash, abs_path) in &upload_files {
            writer
                .start_file(format!("{UPLOADS_PREFIX}{rel_slash}"), text_opts)
                .map_err(|e| format!("Failed adding upload '{rel_slash}' to archive: {e}"))?;
            let mut src = File::open(abs_path)
                .map_err(|e| format!("Failed opening upload '{rel_slash}': {e}"))?;
            io::copy(&mut src, &mut writer)
                .map_err(|e| format!("Failed copying upload '{rel_slash}': {e}"))?;
        }

        writer
            .finish()
            .map_err(|e| format!("Failed finalizing backup archive: {e}"))?;
    }

    fs::rename(&tmp_zip_path, &final_path)
        .map_err(|e| format!("Failed committing backup file {}: {e}", final_path.display()))?;

    let size_bytes = fs::metadata(&final_path).map(|m| m.len()).unwrap_or(0);

    Ok(BackupEntry {
        is_pre_restore_snapshot: file_name.starts_with("pre-restore-"),
        file_name,
        file_path: final_path.to_string_lossy().to_string(),
        size_bytes,
        created_at_iso,
        upload_file_count: upload_files.len(),
        note: clean_note,
    })
}

pub fn validate_backup_archive(archive_path: &Path, pg_bin_dir: &Path, scratch_parent: &Path) -> Result<BackupManifest, String> {
    if !archive_path.is_file() {
        return Err(format!("Backup file not found: {}", archive_path.display()));
    }
    let manifest = read_manifest_from_zip(archive_path)?;

    let temp_guard = TempDirGuard::new(scratch_parent, "validate")?;
    let temp_dump = temp_guard.path().join(DB_DUMP_ENTRY);

    let file = File::open(archive_path)
        .map_err(|e| format!("Could not open backup archive: {e}"))?;
    let mut archive = ZipArchive::new(file)
        .map_err(|e| format!("Corrupt ZIP archive: {e}"))?;

    for idx in 0..archive.len() {
        let entry = archive
            .by_index(idx)
            .map_err(|e| format!("Failed reading archive entry: {e}"))?;
        validate_archive_relative_path(entry.name())?;
    }

    {
        let mut dump_entry = archive
            .by_name(DB_DUMP_ENTRY)
            .map_err(|_| "Backup archive is missing database.dump.".to_string())?;
        if dump_entry.size() == 0 {
            return Err("Backup database.dump is empty.".to_string());
        }
        let mut out = File::create(&temp_dump)
            .map_err(|e| format!("Failed staging dump validation file: {e}"))?;
        io::copy(&mut dump_entry, &mut out)
            .map_err(|e| format!("Failed extracting dump for validation: {e}"))?;
    }

    let pg_restore = pg_bin_dir.join("pg_restore.exe");
    let check = hidden_command(&pg_restore)
        .arg("--list")
        .arg(&temp_dump)
        .output()
        .map_err(|e| format!("Failed running pg_restore validation: {e}"))?;
    if !check.status.success() {
        let stderr = String::from_utf8_lossy(&check.stderr).trim().to_string();
        return Err(format!("Backup archive failed pg_restore integrity check: {stderr}"));
    }

    Ok(manifest)
}

/// Restores database and uploads while the Spring Boot backend is stopped so no active DB connections remain.
pub fn restore_database_and_uploads(
    archive_path: &Path,
    pg_bin_dir: &Path,
    pg_port: u16,
    dirs: &AppDirectories,
    settings: &AppSettings,
) -> Result<usize, String> {
    let temp_guard = TempDirGuard::new(&dirs.backups, "restore")?;
    let dump_path = temp_guard.path().join(DB_DUMP_ENTRY);
    let staged_uploads = temp_guard.path().join("uploads");
    fs::create_dir_all(&staged_uploads)
        .map_err(|e| format!("Failed preparing staged uploads folder: {e}"))?;

    let mut restored_uploads = 0usize;
    {
        let file = File::open(archive_path)
            .map_err(|e| format!("Could not open backup archive: {e}"))?;
        let mut archive = ZipArchive::new(file)
            .map_err(|e| format!("Corrupt backup archive: {e}"))?;

        {
            let mut dump_entry = archive
                .by_name(DB_DUMP_ENTRY)
                .map_err(|_| "Backup archive does not contain database.dump.".to_string())?;
            let mut out = File::create(&dump_path)
                .map_err(|e| format!("Failed extracting database dump: {e}"))?;
            io::copy(&mut dump_entry, &mut out)
                .map_err(|e| format!("Failed copying database dump: {e}"))?;
        }

        for idx in 0..archive.len() {
            let mut entry = archive
                .by_index(idx)
                .map_err(|e| format!("Failed reading archive entry: {e}"))?;
            let entry_name = entry.name().to_string();
            if entry.is_dir() || !entry_name.starts_with(UPLOADS_PREFIX) {
                continue;
            }
            let rel_str = &entry_name[UPLOADS_PREFIX.len()..];
            if rel_str.is_empty() {
                continue;
            }
            let rel_path = validate_archive_relative_path(rel_str)?;
            let dest_path = staged_uploads.join(&rel_path);
            if let Some(parent) = dest_path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed creating upload folder: {e}"))?;
            }
            let mut dest_file = File::create(&dest_path)
                .map_err(|e| format!("Failed extracting upload {}: {e}", rel_str))?;
            io::copy(&mut entry, &mut dest_file)
                .map_err(|e| format!("Failed writing upload {}: {e}", rel_str))?;
            restored_uploads += 1;
        }
    }

    let psql_exe = pg_bin_dir.join("psql.exe");
    let escaped_lit = settings.db_name.replace('\'', "''");
    let escaped_ident = settings.db_name.replace('"', "\"\"");

    let terminate_sql = format!(
        "SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname = '{escaped_lit}' AND pid <> pg_backend_pid();"
    );
    let drop_sql = format!("DROP DATABASE IF EXISTS \"{escaped_ident}\";");
    let create_sql = format!("CREATE DATABASE \"{escaped_ident}\";");

    for sql in [&terminate_sql, &drop_sql, &create_sql] {
        let out = hidden_command(&psql_exe)
            .env("PGPASSWORD", &settings.db_password)
            .arg("-h")
            .arg("127.0.0.1")
            .arg("-p")
            .arg(pg_port.to_string())
            .arg("-U")
            .arg(&settings.db_user)
            .arg("-d")
            .arg("postgres")
            .arg("-v")
            .arg("ON_ERROR_STOP=1")
            .arg("-c")
            .arg(sql)
            .output()
            .map_err(|e| format!("Failed running psql.exe during restore: {e}"))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(format!("Failed resetting database before restore: {stderr}"));
        }
    }

    let pg_restore = pg_bin_dir.join("pg_restore.exe");
    let restore_out = hidden_command(&pg_restore)
        .env("PGPASSWORD", &settings.db_password)
        .arg("-h")
        .arg("127.0.0.1")
        .arg("-p")
        .arg(pg_port.to_string())
        .arg("-U")
        .arg(&settings.db_user)
        .arg("-d")
        .arg(&settings.db_name)
        .arg("--no-owner")
        .arg("--no-privileges")
        .arg("--exit-on-error")
        .arg(&dump_path)
        .output()
        .map_err(|e| format!("Failed running pg_restore.exe: {e}"))?;
    if !restore_out.status.success() {
        let stderr = String::from_utf8_lossy(&restore_out.stderr).trim().to_string();
        return Err(format!("Database restore failed (pg_restore): {stderr}"));
    }

    swap_uploads_directory(&dirs.uploads, &staged_uploads)?;
    Ok(restored_uploads)
}

fn swap_uploads_directory(live_uploads: &Path, staged_uploads: &Path) -> Result<(), String> {
    let prev_uploads = live_uploads.with_file_name("uploads.__pre_restore_tmp");
    if prev_uploads.exists() {
        let _ = fs::remove_dir_all(&prev_uploads);
    }
    let moved_existing = if live_uploads.exists() {
        fs::rename(live_uploads, &prev_uploads)
            .map_err(|e| format!("Failed moving current uploads directory aside: {e}"))?;
        true
    } else {
        false
    };

    if let Err(err) = fs::rename(staged_uploads, live_uploads) {
        if moved_existing {
            let _ = fs::rename(&prev_uploads, live_uploads);
        }
        return Err(format!("Failed installing restored uploads directory: {err}"));
    }

    if moved_existing {
        let _ = fs::remove_dir_all(&prev_uploads);
    }
    Ok(())
}

pub fn delete_backup(backups_dir: &Path, file_name: &str) -> Result<(), String> {
    let clean_name = sanitize_backup_filename(file_name)?;
    let target = backups_dir.join(&clean_name);
    if !target.is_file() {
        return Err(format!("Backup file '{clean_name}' was not found."));
    }
    fs::remove_file(&target)
        .map_err(|e| format!("Failed to delete backup '{clean_name}': {e}"))?;
    Ok(())
}

pub fn export_backup(backups_dir: &Path, file_name: &str, destination_path: &Path) -> Result<(), String> {
    let clean_name = sanitize_backup_filename(file_name)?;
    let source = backups_dir.join(&clean_name);
    if !source.is_file() {
        return Err(format!("Backup file '{clean_name}' was not found."));
    }
    if let Some(parent) = destination_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed preparing export folder: {e}"))?;
        }
    }
    fs::copy(&source, destination_path)
        .map_err(|e| format!("Failed exporting backup to {}: {e}", destination_path.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_path_traversal_backup_names() {
        assert!(sanitize_backup_filename("../secret.zip").is_err());
        assert!(sanitize_backup_filename("sub/backup.zip").is_err());
        assert!(sanitize_backup_filename(r"sub\backup.zip").is_err());
        assert!(sanitize_backup_filename("C:backup.zip").is_err());
        assert!(sanitize_backup_filename("notazip.txt").is_err());
        assert_eq!(
            sanitize_backup_filename("roopam-backup-20261202-235900.zip").unwrap(),
            "roopam-backup-20261202-235900.zip"
        );
    }

    #[test]
    fn rejects_zip_slip_archive_entries() {
        assert!(validate_archive_relative_path("../evil.png").is_err());
        assert!(validate_archive_relative_path("/abs/file.png").is_err());
        assert!(validate_archive_relative_path(r"uploads\logo.png").is_err());
        assert!(validate_archive_relative_path("C:evil.png").is_err());
        assert_eq!(
            validate_archive_relative_path("uploads/products/bag-1.png").unwrap(),
            PathBuf::from("uploads").join("products").join("bag-1.png")
        );
    }

    #[test]
    fn lists_and_exports_valid_backup_archives() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("roopam_backup_test_{nanos}"));
        let backups_dir = root.join("backups");
        fs::create_dir_all(&backups_dir).unwrap();

        let archive_path = backups_dir.join("roopam-backup-20261202-120000.zip");
        {
            let file = File::create(&archive_path).unwrap();
            let mut writer = ZipWriter::new(file);
            let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
            let manifest = BackupManifest {
                format_version: 1,
                app_name: "Roopam Bag Mall".to_string(),
                created_at_iso: "2026-12-02T12:00:00Z".to_string(),
                db_name: "inventory_management".to_string(),
                upload_file_count: 2,
                note: Some("Pre-stocktake".to_string()),
            };
            writer.start_file(MANIFEST_ENTRY, opts).unwrap();
            writer
                .write_all(serde_json::to_string(&manifest).unwrap().as_bytes())
                .unwrap();
            writer.finish().unwrap();
        }

        let listing = list_backups(&backups_dir).unwrap();
        assert_eq!(listing.backups.len(), 1);
        assert_eq!(listing.backups[0].upload_file_count, 2);
        assert_eq!(listing.backups[0].note.as_deref(), Some("Pre-stocktake"));
        assert!(!listing.backups[0].is_pre_restore_snapshot);

        let exported = root.join("exports").join("usb-copy.zip");
        export_backup(&backups_dir, "roopam-backup-20261202-120000.zip", &exported).unwrap();
        assert!(exported.is_file());

        delete_backup(&backups_dir, "roopam-backup-20261202-120000.zip").unwrap();
        assert!(list_backups(&backups_dir).unwrap().backups.is_empty());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    #[ignore = "Launches bundled PostgreSQL and Spring Boot backend locally to verify full backup/restore"]
    fn live_postgres_and_backend_backup_restore_roundtrip() {
        use crate::backend;
        use crate::config::load_or_create_settings;
        use crate::job_object::JobObject;
        use crate::paths::{find_backend_jar, find_java_executable, find_postgres_bin_dir, AppDirectories};
        use crate::postgres;

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let test_root = std::env::temp_dir().join(format!("roopam_e2e_backup_{nanos}"));
        let dirs = AppDirectories {
            root: test_root.clone(),
            postgres: test_root.join("postgres"),
            uploads: test_root.join("uploads"),
            backups: test_root.join("backups"),
            config: test_root.join("config"),
            logs: test_root.join("logs"),
        };
        for p in [&dirs.root, &dirs.postgres, &dirs.uploads, &dirs.backups, &dirs.config, &dirs.logs] {
            fs::create_dir_all(p).unwrap();
        }

        let mut settings = load_or_create_settings(&dirs.config).unwrap();
        settings.preferred_pg_port = 54341;
        let job = JobObject::new().unwrap();
        let pg_bin_dir = find_postgres_bin_dir(None).unwrap();
        let java_exe = find_java_executable(None).unwrap();
        let jar_path = find_backend_jar(None).unwrap();

        postgres::ensure_cluster_initialized(&pg_bin_dir, &dirs.postgres, &dirs.config, &dirs.logs, &settings).unwrap();
        let (pg_child, pg_port) = postgres::start_postgres(
            &pg_bin_dir,
            &dirs.postgres,
            &dirs.config,
            &dirs.logs,
            &mut settings,
            &job,
        )
        .unwrap();
        postgres::ensure_database_exists(&pg_bin_dir, pg_port, &settings).unwrap();

        let setup_token = "e2e-setup-token-1234567890123456";
        let shutdown_token = "e2e-shutdown-token-1234567890123";

        let (backend_child, backend_port) = backend::start_backend(
            &java_exe,
            &jar_path,
            &dirs,
            &settings,
            pg_port,
            setup_token,
            shutdown_token,
            &job,
        )
        .unwrap();

        let http = reqwest::blocking::Client::builder()
            .no_proxy()
            .timeout(std::time::Duration::from_secs(10))
            .build()
            .unwrap();
        let base_url = format!("http://127.0.0.1:{backend_port}/api/v1");

        // 1. Initialize initial admin + seed upload file + create category "Backup Travel"
        let setup_resp = http
            .post(format!("{base_url}/setup/admin"))
            .header("X-Setup-Token", setup_token)
            .json(&serde_json::json!({
                "name": "Owner",
                "email": "owner@roopam.local",
                "password": "StrongPassword123!"
            }))
            .send()
            .unwrap();
        assert!(setup_resp.status().is_success(), "Setup admin failed: {:?}", setup_resp.status());
        let auth_json: serde_json::Value = setup_resp.json().unwrap();
        let jwt = auth_json["token"].as_str().unwrap().to_string();

        let cat_resp = http
            .post(format!("{base_url}/categories"))
            .bearer_auth(&jwt)
            .json(&serde_json::json!({
                "name": "Snapshot Category",
                "description": "Before mutation"
            }))
            .send()
            .unwrap();
        assert!(cat_resp.status().is_success(), "Create category failed: {:?}", cat_resp.status());

        fs::create_dir_all(dirs.uploads.join("products")).unwrap();
        fs::write(dirs.uploads.join("products").join("keep.txt"), b"original-upload").unwrap();

        // 2. Create backup archive
        let created_backup = create_backup(
            &pg_bin_dir,
            pg_port,
            &dirs,
            &settings,
            Some("E2E checkpoint".to_string()),
            "roopam-backup",
        )
        .unwrap();
        assert_eq!(created_backup.upload_file_count, 1);

        // 3. Mutate DB and uploads AFTER backup
        let mutate_resp = http
            .post(format!("{base_url}/categories"))
            .bearer_auth(&jwt)
            .json(&serde_json::json!({
                "name": "Post-Backup Ephemeral Category",
                "description": "Should vanish after restore"
            }))
            .send()
            .unwrap();
        assert!(mutate_resp.status().is_success());
        fs::write(dirs.uploads.join("products").join("extra.txt"), b"should-be-removed").unwrap();

        // 4. Validate, take safety snapshot, stop backend, restore, restart backend
        let archive_path = PathBuf::from(&created_backup.file_path);
        let manifest = validate_backup_archive(&archive_path, &pg_bin_dir, &dirs.backups).unwrap();
        assert_eq!(manifest.upload_file_count, 1);

        let safety = create_backup(
            &pg_bin_dir,
            pg_port,
            &dirs,
            &settings,
            Some("Automatic pre-restore safety snapshot".to_string()),
            "pre-restore",
        )
        .unwrap();
        assert!(safety.is_pre_restore_snapshot);

        backend::stop_backend(backend_child, Some(backend_port), shutdown_token);

        let restored_count =
            restore_database_and_uploads(&archive_path, &pg_bin_dir, pg_port, &dirs, &settings)
                .unwrap();
        assert_eq!(restored_count, 1);

        let (restarted_child, restarted_port) = backend::start_backend(
            &java_exe,
            &jar_path,
            &dirs,
            &settings,
            pg_port,
            setup_token,
            shutdown_token,
            &job,
        )
        .unwrap();

        // 5. Verify restored database + login + uploads state
        let new_base = format!("http://127.0.0.1:{restarted_port}/api/v1");
        let login_resp = http
            .post(format!("{new_base}/auth/login"))
            .json(&serde_json::json!({
                "email": "owner@roopam.local",
                "password": "StrongPassword123!"
            }))
            .send()
            .unwrap();
        assert!(login_resp.status().is_success(), "Restored admin login failed");
        let new_jwt = login_resp.json::<serde_json::Value>().unwrap()["token"]
            .as_str()
            .unwrap()
            .to_string();

        let cats: Vec<serde_json::Value> = http
            .get(format!("{new_base}/categories"))
            .bearer_auth(&new_jwt)
            .send()
            .unwrap()
            .json()
            .unwrap();
        let names: Vec<&str> = cats.iter().filter_map(|c| c["name"].as_str()).collect();
        assert!(names.contains(&"Snapshot Category"));
        assert!(!names.contains(&"Post-Backup Ephemeral Category"));

        assert_eq!(
            fs::read(dirs.uploads.join("products").join("keep.txt")).unwrap(),
            b"original-upload"
        );
        assert!(!dirs.uploads.join("products").join("extra.txt").exists());

        // Cleanup children and temp dir
        backend::stop_backend(restarted_child, Some(restarted_port), shutdown_token);
        postgres::stop_postgres(&pg_bin_dir, &dirs.postgres, pg_child);
        let _ = fs::remove_dir_all(&test_root);
    }
}
