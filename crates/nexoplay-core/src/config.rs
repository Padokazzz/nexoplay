//! Configuração por usuário, salva no diretório de configuração do
//! sistema operacional (Linux: `~/.config/nexoplay`, macOS:
//! `~/Library/Application Support/nexoplay`, Windows:
//! `%APPDATA%\nexoplay`).
//!
//! Cada pessoa instala o NexoPlay e configura as próprias contas:
//! nenhuma credencial fica no código nem no repositório. A chave da
//! API da Steam, quando informada, é guardada apenas nesse arquivo
//! local e nunca é devolvida integralmente à interface.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Campos que a interface pode alterar (lista branca).
pub const EDITABLE_FIELDS: [&str; 9] = [
    "steam_id",
    "steam_api_key",
    "steam_path",
    "heroic_path",
    "lutris_path",
    "hydra_path",
    "rom_dirs",
    "emulator_commands",
    "demo_mode",
];

pub fn default_emulators() -> BTreeMap<String, String> {
    [
        ("ps2", "pcsx2-qt {rom}"),
        ("gc", "dolphin-emu -b -e {rom}"),
        ("wii", "dolphin-emu -b -e {rom}"),
        ("psp", "PPSSPPSDL {rom}"),
        ("psx", "duckstation-qt {rom}"),
        ("default", "retroarch -L {rom}"),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect()
}

/// Diretório pessoal do usuário, por sistema operacional.
pub fn home_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(profile) = std::env::var("USERPROFILE") {
            return PathBuf::from(profile);
        }
    }
    std::env::var("HOME").map(PathBuf::from).unwrap_or_default()
}

/// Diretório de configuração do NexoPlay neste sistema.
pub fn config_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join("nexoplay");
        }
    }
    #[cfg(target_os = "macos")]
    {
        return home_dir()
            .join("Library")
            .join("Application Support")
            .join("nexoplay");
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            if !xdg.is_empty() {
                return PathBuf::from(xdg).join("nexoplay");
            }
        }
        home_dir().join(".config").join("nexoplay")
    }
    #[cfg(target_os = "windows")]
    {
        home_dir().join("AppData").join("Roaming").join("nexoplay")
    }
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

/// Caminho padrão da Steam por sistema operacional.
fn default_steam_path() -> String {
    #[cfg(target_os = "windows")]
    {
        return "C:/Program Files (x86)/Steam".to_string();
    }
    #[cfg(target_os = "macos")]
    {
        return "~/Library/Application Support/Steam".to_string();
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        "~/.steam/steam".to_string()
    }
}

/// Caminho padrão do Heroic por sistema operacional.
fn default_heroic_path() -> String {
    #[cfg(target_os = "windows")]
    {
        return "~/AppData/Roaming/heroic".to_string();
    }
    #[cfg(target_os = "macos")]
    {
        return "~/Library/Application Support/heroic".to_string();
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        "~/.config/heroic".to_string()
    }
}

/// Caminho padrão do Hydra por sistema operacional.
fn default_hydra_path() -> String {
    #[cfg(target_os = "windows")]
    {
        return "~/AppData/Roaming/hydra".to_string();
    }
    #[cfg(target_os = "macos")]
    {
        return "~/Library/Application Support/hydra".to_string();
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        "~/.config/hydra".to_string()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub steam_id: String,
    pub steam_api_key: String,
    pub steam_path: String,
    pub heroic_path: String,
    pub lutris_path: String,
    pub hydra_path: String,
    pub rom_dirs: Vec<String>,
    pub emulator_commands: BTreeMap<String, String>,
    pub demo_mode: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            steam_id: String::new(),
            steam_api_key: String::new(),
            steam_path: default_steam_path(),
            heroic_path: default_heroic_path(),
            // Lutris é Linux; nos demais sistemas a fonte só fica vazia.
            lutris_path: "~/.local/share/lutris".to_string(),
            hydra_path: default_hydra_path(),
            rom_dirs: vec!["~/Emulation/roms".to_string()],
            emulator_commands: default_emulators(),
            demo_mode: false,
        }
    }
}

impl Config {
    /// Carrega do disco; arquivo ausente ou inválido vira o padrão,
    /// e campos fora da lista branca são ignorados.
    pub fn load() -> Self {
        Self::load_from(&config_path())
    }

    pub fn load_from(path: &std::path::Path) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        let Ok(raw) = serde_json::from_str::<serde_json::Value>(&text) else {
            return Self::default();
        };
        let mut filtered = serde_json::Map::new();
        if let Some(map) = raw.as_object() {
            for field in EDITABLE_FIELDS {
                if let Some(value) = map.get(field) {
                    filtered.insert(field.to_string(), value.clone());
                }
            }
        }
        serde_json::from_value(serde_json::Value::Object(filtered)).unwrap_or_default()
    }

    /// Salva com permissão 600 onde o sistema permite (Unix).
    pub fn save(&self) -> std::io::Result<PathBuf> {
        self.save_to(&config_path())
    }

    pub fn save_to(&self, path: &std::path::Path) -> std::io::Result<PathBuf> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(self).unwrap_or_default() + "\n";
        std::fs::write(path, text)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
        }
        Ok(path.to_path_buf())
    }

    /// Aplica valores vindos da interface, só da lista branca.
    /// A chave mascarada ou vazia mantém a chave atual.
    pub fn update(&mut self, values: &serde_json::Value) {
        let Some(map) = values.as_object() else { return };
        let mut current = serde_json::to_value(&*self).unwrap_or_default();
        if let Some(current_map) = current.as_object_mut() {
            for field in EDITABLE_FIELDS {
                let Some(value) = map.get(field) else { continue };
                if field == "steam_api_key"
                    && (value.as_str() == Some("") || value.as_str() == Some("********"))
                {
                    continue;
                }
                current_map.insert(field.to_string(), value.clone());
            }
        }
        if let Ok(updated) = serde_json::from_value::<Config>(current) {
            *self = updated;
        }
    }

    /// Representação segura para a interface: chave sempre mascarada.
    pub fn public_json(&self) -> serde_json::Value {
        let mut value = serde_json::to_value(self).unwrap_or_default();
        if let Some(map) = value.as_object_mut() {
            map.insert(
                "steam_api_key".to_string(),
                serde_json::Value::String(
                    if self.steam_api_key.is_empty() { "" } else { "********" }.to_string(),
                ),
            );
        }
        value
    }

    /// Expande `~` inicial para o diretório pessoal.
    pub fn expand(&self, value: &str) -> PathBuf {
        if let Some(rest) = value.strip_prefix("~/") {
            home_dir().join(rest)
        } else if value == "~" {
            home_dir()
        } else {
            PathBuf::from(value)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chave_mascarada_nunca_vaza() {
        let mut config = Config::default();
        config.steam_api_key = "segredo".to_string();
        assert_eq!(config.public_json()["steam_api_key"], "********");
        config.update(&serde_json::json!({"steam_api_key": "********"}));
        assert_eq!(config.steam_api_key, "segredo");
        config.update(&serde_json::json!({"steam_api_key": ""}));
        assert_eq!(config.steam_api_key, "segredo");
    }

    #[test]
    fn update_respeita_lista_branca() {
        let mut config = Config::default();
        config.update(&serde_json::json!({"steam_id": "123", "campo_inventado": true}));
        assert_eq!(config.steam_id, "123");
        assert!(config.public_json().get("campo_inventado").is_none());
    }

    #[test]
    fn expand_resolve_til() {
        let config = Config::default();
        assert_eq!(config.expand("~/Emulation/roms"), home_dir().join("Emulation/roms"));
        assert_eq!(config.expand("/tmp/x"), PathBuf::from("/tmp/x"));
    }
}
