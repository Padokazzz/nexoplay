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
use std::path::{Path, PathBuf};

/// Campos que a interface pode alterar (lista branca).
pub const EDITABLE_FIELDS: [&str; 18] = [
    "steam_id",
    "steam_api_key",
    "steam_path",
    "heroic_path",
    "lutris_path",
    "hydra_path",
    "rom_dirs",
    "emulator_commands",
    "demo_mode",
    "show_steam_tools",
    "show_launchers",
    "moonlight_overlay",
    "auto_check_updates",
    "favorites",
    "collections",
    "sort_order",
    "play_history",
    "play_counts",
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

fn default_true() -> bool {
    true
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

/// Caminhos candidatos conhecidos de cada fonte, em ordem de
/// preferência: instalação nativa do Linux, Flatpak, Snap, macOS e
/// Windows. A detecção testa todos e usa o primeiro que existir,
/// então o mesmo binário acha as fontes em qualquer dispositivo,
/// sem o usuário configurar caminho na mão.
pub fn steam_candidates() -> Vec<&'static str> {
    vec![
        "~/.local/share/Steam",
        "~/.steam/steam",
        "~/.steam/root",
        "~/.var/app/com.valvesoftware.Steam/.local/share/Steam",
        "~/snap/steam/common/.local/share/Steam",
        "~/snap/steam/common/.steam/steam",
        "~/Library/Application Support/Steam",
        "C:/Program Files (x86)/Steam",
        "C:/Program Files/Steam",
    ]
}

pub fn heroic_candidates() -> Vec<&'static str> {
    vec![
        "~/.config/heroic",
        "~/.var/app/com.heroicgameslauncher.hgl/config/heroic",
        "~/snap/heroic/common/.config/heroic",
        "~/Library/Application Support/heroic",
        "~/AppData/Roaming/heroic",
    ]
}

pub fn lutris_candidates() -> Vec<&'static str> {
    vec![
        "~/.local/share/lutris",
        "~/.var/app/net.lutris.Lutris/data/lutris",
        "~/snap/lutris/common/.local/share/lutris",
    ]
}

pub fn hydra_candidates() -> Vec<&'static str> {
    vec![
        "~/.config/hydra",
        "~/.var/app/gg.hydralauncher.Hydra/config/hydra",
        "~/snap/hydra/common/.config/hydra",
        "~/Library/Application Support/hydra",
        "~/AppData/Roaming/hydra",
    ]
}

/// Pastas de ROMs comuns (EmuDeck e convenções usuais). Todas as que
/// existirem entram na lista, sem duplicar.
pub fn rom_candidates() -> Vec<&'static str> {
    vec![
        "~/Emulation/roms",
        "~/ROMs",
        "~/roms",
        "~/Games/ROMs",
        "~/Games/roms",
        "~/Documents/ROMs",
        "C:/Emulation/roms",
        "D:/Emulation/roms",
    ]
}

/// Expande `~` usando um diretório pessoal explícito (injeção p/ testes).
pub fn expand_with_home(home: &Path, value: &str) -> PathBuf {
    if let Some(rest) = value.strip_prefix("~/") {
        home.join(rest)
    } else if value == "~" {
        home.to_path_buf()
    } else {
        PathBuf::from(value)
    }
}

/// Escolhe o caminho de uma fonte: o configurado pelo usuário, se
/// existir, tem prioridade e nunca é sobrescrito; senão, o primeiro
/// candidato que existir; se nenhum existir, mantém o configurado
/// (ou o primeiro candidato, quando não há configurado).
pub fn select_candidate(
    configured: &str,
    candidates: &[&str],
    home: &Path,
) -> String {
    if !configured.is_empty() && expand_with_home(home, configured).is_dir() {
        return configured.to_string();
    }
    for candidate in candidates {
        if expand_with_home(home, candidate).is_dir() {
            return (*candidate).to_string();
        }
    }
    if configured.is_empty() {
        candidates.first().copied().unwrap_or_default().to_string()
    } else {
        configured.to_string()
    }
}

/// Soma às pastas configuradas as pastas comuns que existirem,
/// sem duplicar (comparando o caminho expandido).
pub fn merge_rom_dirs(configured: &[String], candidates: &[&str], home: &Path) -> Vec<String> {
    let mut result: Vec<String> = Vec::new();
    let mut seen: Vec<PathBuf> = Vec::new();
    for dir in configured {
        let expanded = expand_with_home(home, dir);
        if !seen.contains(&expanded) {
            seen.push(expanded);
            result.push(dir.clone());
        }
    }
    for candidate in candidates {
        let expanded = expand_with_home(home, candidate);
        if expanded.is_dir() && !seen.contains(&expanded) {
            seen.push(expanded);
            result.push((*candidate).to_string());
        }
    }
    if result.is_empty() {
        result.push("~/Emulation/roms".to_string());
    }
    result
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
    /// Mostrar ferramentas da Steam (Proton, runtimes, Steamworks)
    /// na biblioteca. Padrão: ocultas, só aparecem se selecionado.
    pub show_steam_tools: bool,
    /// Mostrar lançadores (Ubisoft Connect, Epic Games Launcher,
    /// EA app...) na biblioteca. Padrão: ocultos, não são jogos.
    pub show_launchers: bool,
    /// Abrir por cima da Steam ao abrir o Steam Big Picture pelo
    /// Moonlight (integração com o Sunshine local). Padrão desligado.
    pub moonlight_overlay: bool,
    /// Verificar atualizações do NexoPlay no GitHub ao abrir. Padrão ligado.
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    /// IDs dos jogos favoritos do usuário.
    pub favorites: Vec<String>,
    /// Coleções personalizadas do usuário (nome -> lista de game IDs).
    #[serde(default)]
    pub collections: BTreeMap<String, Vec<String>>,
    /// Ordenação da biblioteca: name | recent | installed_first.
    pub sort_order: String,
    /// Última vez que cada jogo foi aberto pelo NexoPlay
    /// (id -> epoch), para "continuar jogando" de verdade.
    pub play_history: BTreeMap<String, i64>,
    /// Quantas vezes cada jogo foi aberto pelo NexoPlay
    /// (id -> aberturas), para "mais jogados" de verdade.
    #[serde(default)]
    pub play_counts: BTreeMap<String, u64>,
}

impl Default for Config {
    fn default() -> Self {
        let mut config = Self {
            steam_id: String::new(),
            steam_api_key: String::new(),
            steam_path: String::new(),
            heroic_path: String::new(),
            lutris_path: String::new(),
            hydra_path: String::new(),
            rom_dirs: Vec::new(),
            emulator_commands: default_emulators(),
            demo_mode: false,
            show_steam_tools: false,
            show_launchers: false,
            moonlight_overlay: false,
            auto_check_updates: true,
            favorites: Vec::new(),
            collections: BTreeMap::new(),
            sort_order: "name".to_string(),
            play_history: BTreeMap::new(),
            play_counts: BTreeMap::new(),
        };
        config.detect_sources(&home_dir());
        config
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
        let mut config: Config =
            serde_json::from_value(serde_json::Value::Object(filtered)).unwrap_or_default();
        // Caminho salvo que não existe mais (ex.: default antigo, ou a
        // fonte virou Flatpak) é substituído pelo detectado; caminho
        // do usuário que existe nunca é sobrescrito.
        config.detect_sources(&home_dir());
        config
    }

    /// Detecta automaticamente onde cada fonte está neste dispositivo,
    /// testando os caminhos candidatos conhecidos de cada sistema e
    /// formato de instalação (nativo, Flatpak, Snap, macOS, Windows).
    pub fn detect_sources(&mut self, home: &Path) {
        self.steam_path = select_candidate(&self.steam_path, &steam_candidates(), home);
        self.heroic_path = select_candidate(&self.heroic_path, &heroic_candidates(), home);
        self.lutris_path = select_candidate(&self.lutris_path, &lutris_candidates(), home);
        self.hydra_path = select_candidate(&self.hydra_path, &hydra_candidates(), home);
        self.rom_dirs = merge_rom_dirs(&self.rom_dirs, &rom_candidates(), home);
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
        // Campo limpo ou apontando para onde não existe volta a ser
        // detectado automaticamente neste dispositivo.
        self.detect_sources(&home_dir());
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
        expand_with_home(&home_dir(), value)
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
    fn ferramentas_steam_ocultas_por_padrao_e_editaveis() {
        let mut config = Config::default();
        assert!(!config.show_steam_tools);
        assert_eq!(config.public_json()["show_steam_tools"], false);
        config.update(&serde_json::json!({"show_steam_tools": true}));
        assert!(config.show_steam_tools);
        config.update(&serde_json::json!({"show_steam_tools": false}));
        assert!(!config.show_steam_tools);
    }

    #[test]
    fn lancadores_ocultos_por_padrao_e_editaveis() {
        let mut config = Config::default();
        assert!(!config.show_launchers);
        assert_eq!(config.public_json()["show_launchers"], false);
        config.update(&serde_json::json!({"show_launchers": true}));
        assert!(config.show_launchers);
    }

    #[test]
    fn colecoes_persistidas_e_editaveis() {
        let mut config = Config::default();
        assert!(config.collections.is_empty());
        config.update(&serde_json::json!({
            "collections": { "Co-op": ["steam:440"] }
        }));
        assert_eq!(
            config.collections.get("Co-op"),
            Some(&vec!["steam:440".to_string()])
        );
        assert_eq!(
            config.public_json()["collections"]["Co-op"],
            serde_json::json!(["steam:440"])
        );
    }
    }

    #[test]
    fn moonlight_overlay_desligado_por_padrao_e_editavel() {
        let mut config = Config::default();
        assert!(!config.moonlight_overlay);
        config.update(&serde_json::json!({"moonlight_overlay": true}));
        assert!(config.moonlight_overlay);
    }

    #[test]
    fn expand_resolve_til() {
        let config = Config::default();
        assert_eq!(config.expand("~/Emulation/roms"), home_dir().join("Emulation/roms"));
        assert_eq!(config.expand("/tmp/x"), PathBuf::from("/tmp/x"));
    }
    fn temp_home(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "nexoplay-config-test-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn detecta_flatpak_do_heroic_e_do_lutris() {
        let home = temp_home("flatpak");
        std::fs::create_dir_all(
            home.join(".var/app/com.heroicgameslauncher.hgl/config/heroic"),
        )
        .unwrap();
        std::fs::create_dir_all(home.join(".var/app/net.lutris.Lutris/data/lutris")).unwrap();
        let mut config = Config {
            steam_path: String::new(),
            heroic_path: String::new(),
            lutris_path: String::new(),
            hydra_path: String::new(),
            rom_dirs: Vec::new(),
            ..Config::default()
        };
        config.detect_sources(&home);
        assert_eq!(
            config.heroic_path,
            "~/.var/app/com.heroicgameslauncher.hgl/config/heroic"
        );
        assert_eq!(config.lutris_path, "~/.var/app/net.lutris.Lutris/data/lutris");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn caminho_do_usuario_que_existe_nunca_e_sobrescrito() {
        let home = temp_home("prioridade");
        std::fs::create_dir_all(home.join("minha-steam")).unwrap();
        std::fs::create_dir_all(home.join(".local/share/Steam")).unwrap();
        let chosen = select_candidate("~/minha-steam", &steam_candidates(), &home);
        assert_eq!(chosen, "~/minha-steam");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn caminho_salvo_inexistente_cai_para_o_candidato() {
        let home = temp_home("inexistente");
        std::fs::create_dir_all(home.join(".config/heroic")).unwrap();
        let chosen = select_candidate("~/.config/heroic-antigo", &heroic_candidates(), &home);
        assert_eq!(chosen, "~/.config/heroic");
        // Sem nenhum candidato no disco, mantém o configurado.
        let home2 = temp_home("vazio");
        assert_eq!(
            select_candidate("~/onde/eu/quero", &heroic_candidates(), &home2),
            "~/onde/eu/quero"
        );
        let _ = std::fs::remove_dir_all(&home);
        let _ = std::fs::remove_dir_all(&home2);
    }

    #[test]
    fn roms_soma_pastas_existentes_sem_duplicar() {
        let home = temp_home("roms");
        std::fs::create_dir_all(home.join("Emulation/roms")).unwrap();
        std::fs::create_dir_all(home.join("ROMs")).unwrap();
        let dirs = merge_rom_dirs(
            &["~/Emulation/roms".to_string()],
            &rom_candidates(),
            &home,
        );
        assert_eq!(dirs, vec!["~/Emulation/roms".to_string(), "~/ROMs".to_string()]);
        let _ = std::fs::remove_dir_all(&home);
    }
}
