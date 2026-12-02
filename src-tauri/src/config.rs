use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub jwt_secret: String,
    pub db_user: String,
    pub db_password: String,
    pub db_name: String,
    pub preferred_pg_port: u16,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            jwt_secret: random_hex(64),
            db_user: "roopam".to_string(),
            db_password: random_hex(24),
            db_name: "inventory_management".to_string(),
            preferred_pg_port: 54329,
        }
    }
}

pub fn random_hex(byte_len: usize) -> String {
    let mut bytes = vec![0u8; byte_len];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

pub fn load_or_create_settings(config_dir: &Path) -> Result<AppSettings, String> {
    let path = config_dir.join("settings.json");
    if path.is_file() {
        let raw = fs::read_to_string(&path)
            .map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
        let mut settings: AppSettings = serde_json::from_str(&raw)
            .map_err(|e| format!("Failed to parse {}: {e}", path.display()))?;
        let mut updated = false;
        if settings.jwt_secret.len() < 32 {
            settings.jwt_secret = random_hex(64);
            updated = true;
        }
        if settings.db_password.is_empty() {
            settings.db_password = random_hex(24);
            updated = true;
        }
        if settings.db_user.is_empty() {
            settings.db_user = "roopam".to_string();
            updated = true;
        }
        if settings.db_name.is_empty() {
            settings.db_name = "inventory_management".to_string();
            updated = true;
        }
        if settings.preferred_pg_port == 0 {
            settings.preferred_pg_port = 54329;
            updated = true;
        }
        if updated {
            save_settings(config_dir, &settings)?;
        }
        return Ok(settings);
    }

    let settings = AppSettings::default();
    save_settings(config_dir, &settings)?;
    Ok(settings)
}

pub fn save_settings(config_dir: &Path, settings: &AppSettings) -> Result<(), String> {
    let path = config_dir.join("settings.json");
    let tmp_path = config_dir.join("settings.json.tmp");
    let serialized = serde_json::to_string_pretty(settings)
        .map_err(|e| format!("Failed to serialize settings: {e}"))?;
    fs::write(&tmp_path, serialized)
        .map_err(|e| format!("Failed to write {}: {e}", tmp_path.display()))?;
    fs::rename(&tmp_path, &path)
        .map_err(|e| format!("Failed to commit {}: {e}", path.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn generates_and_persists_unique_secrets() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("roopam_cfg_test_{unique}"));
        fs::create_dir_all(&dir).unwrap();

        let created = load_or_create_settings(&dir).unwrap();
        assert!(created.jwt_secret.len() >= 64);
        assert!(!created.db_password.is_empty());
        assert_eq!(created.db_user, "roopam");
        assert_eq!(created.db_name, "inventory_management");

        let reloaded = load_or_create_settings(&dir).unwrap();
        assert_eq!(created.jwt_secret, reloaded.jwt_secret);
        assert_eq!(created.db_password, reloaded.db_password);

        let _ = fs::remove_dir_all(&dir);
    }
}
