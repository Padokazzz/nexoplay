//! Fonte Heroic Games Launcher (Epic, GOG e Amazon).
//!
//! Lê os JSONs locais do Heroic de forma tolerante: a biblioteca em
//! cache mostra também jogos não instalados, para navegar sem baixar.
//! A abertura usa o protocolo `heroic://launch` do próprio Heroic,
//! via abridor de URLs de cada sistema operacional. Para instalar:
//! na Epic, se o `legendary` que o Heroic usa estiver presente nos
//! arquivos dele, o download é disparado por ele (mesma conta e
//! mesma pasta do Heroic); nos demais casos o protocolo do Heroic
//! abre o jogo lá, onde ele mesmo pede a instalação.

use super::{entries, load_json, text_field};
use crate::config::Config;
use crate::models::{sort_by_title, Activity, Game};
use std::collections::{BTreeMap, HashSet};

/// (arquivo relativo, loja) conhecidos nas versões atuais do Heroic.
const LIBRARY_FILES: [(&str, &str); 3] = [
    ("store_cache/legendary_library.json", "epic"),
    ("store_cache/gog_library.json", "gog"),
    ("store_cache/nile_library.json", "amazon"),
];
const INSTALLED_FILES: [&str; 3] = [
    "legendaryConfig/legendary/installed.json",
    "gog_store/installed.json",
    "nile_config/nile/installed.json",
];

/// Nome do runner que o protocolo do Heroic espera por loja.
fn runner_for(store: &str) -> &str {
    match store {
        "epic" => "legendary",
        "amazon" => "nile",
        other => other, // gog
    }
}

/// Pasta de instalação padrão configurada no Heroic, se houver.
fn default_install_path(root: &std::path::Path, config: &Config) -> String {
    if let Some(payload) = load_json(&root.join("config.json")) {
        for key in ["defaultInstallPath", "default_install_path"] {
            let value = payload
                .get("general")
                .map(|g| text_field(g, &[key]))
                .unwrap_or_default();
            if !value.is_empty() {
                return config.expand(&value).to_string_lossy().to_string();
            }
        }
    }
    config.expand("~/Games/Heroic").to_string_lossy().to_string()
}

/// Comando de instalação de um jogo do Heroic. Epic com legendary
/// presente: download direto por ele, com a configuração do
/// Heroic. Senão: protocolo do Heroic, que abre o jogo lá e pede
/// a instalação (reserva honesta, sem inventar caminho).
fn install_command(
    root: &std::path::Path,
    config: &Config,
    store: &str,
    app_name: &str,
) -> Vec<String> {
    let safe_app = !app_name.is_empty()
        && app_name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    if store == "epic" && safe_app {
        for relative in [
            "tools/legendary/legendary",
            "tools/legendary/legendary.exe",
            "legendaryConfig/legendary/legendary",
        ] {
            let binary = root.join(relative);
            if binary.is_file() {
                let legendary_config = root.join("legendaryConfig").join("legendary");
                #[cfg(unix)]
                {
                    return vec![
                        "env".to_string(),
                        format!("LEGENDARY_CONFIG_PATH={}", legendary_config.display()),
                        binary.to_string_lossy().to_string(),
                        "install".to_string(),
                        app_name.to_string(),
                        "--base-path".to_string(),
                        default_install_path(root, config),
                        "-y".to_string(),
                    ];
                }
                #[cfg(not(unix))]
                {
                    let _ = legendary_config;
                    return vec![
                        binary.to_string_lossy().to_string(),
                        "install".to_string(),
                        app_name.to_string(),
                        "--base-path".to_string(),
                        default_install_path(root, config),
                        "-y".to_string(),
                    ];
                }
            }
        }
    }
    open_url_command(&format!(
        "heroic://launch?appName={app_name}&runner={}",
        runner_for(store)
    ))
}

/// Comando de desinstalação: Epic com legendary presente usa
/// `legendary uninstall`; demais casos abrem o Heroic no jogo
/// (reserva honesta, ele confirma por lá).
fn uninstall_command(
    root: &std::path::Path,
    store: &str,
    app_name: &str,
) -> Vec<String> {
    let safe_app = !app_name.is_empty()
        && app_name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    if store == "epic" && safe_app {
        for relative in [
            "tools/legendary/legendary",
            "tools/legendary/legendary.exe",
            "legendaryConfig/legendary/legendary",
        ] {
            let binary = root.join(relative);
            if binary.is_file() {
                let legendary_config = root.join("legendaryConfig").join("legendary");
                #[cfg(unix)]
                {
                    return vec![
                        "env".to_string(),
                        format!("LEGENDARY_CONFIG_PATH={}", legendary_config.display()),
                        binary.to_string_lossy().to_string(),
                        "uninstall".to_string(),
                        app_name.to_string(),
                        "-y".to_string(),
                    ];
                }
                #[cfg(not(unix))]
                {
                    let _ = legendary_config;
                    return vec![
                        binary.to_string_lossy().to_string(),
                        "uninstall".to_string(),
                        app_name.to_string(),
                        "-y".to_string(),
                    ];
                }
            }
        }
    }
    open_url_command(&format!(
        "heroic://launch?appName={app_name}&runner={}",
        runner_for(store)
    ))
}

/// Comando para abrir uma URL no sistema atual.
pub fn open_url_command(url: &str) -> Vec<String> {
    #[cfg(target_os = "windows")]
    {
        return vec![
            "cmd".to_string(),
            "/C".to_string(),
            "start".to_string(),
            String::new(),
            url.to_string(),
        ];
    }
    #[cfg(target_os = "macos")]
    {
        return vec!["open".to_string(), url.to_string()];
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        vec!["xdg-open".to_string(), url.to_string()]
    }
}

pub fn discover(config: &Config) -> Vec<Game> {
    let root = config.expand(&config.heroic_path);
    let mut installed_ids: HashSet<String> = HashSet::new();
    let mut installed_sizes: std::collections::HashMap<String, u64> =
        std::collections::HashMap::new();
    let mut installed_paths: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();
    for relative in INSTALLED_FILES {
        for entry in entries(load_json(&root.join(relative))) {
            let app_name = text_field(&entry, &["app_name", "appName"]);
            if !app_name.is_empty() {
                if let Some(size) = ["install_size", "size", "disk_size"]
                    .iter()
                    .find_map(|k| entry.get(k).and_then(|v| v.as_u64()))
                {
                    installed_sizes.insert(app_name.clone(), size);
                }
                // Pasta de instalação: acompanhar o jogo aberto.
                let path = text_field(
                    &entry,
                    &["install_path", "installPath", "path", "executable"],
                );
                if !path.is_empty() {
                    installed_paths.insert(app_name.clone(), path);
                }
                installed_ids.insert(app_name);
            }
        }
    }

    let mut games: BTreeMap<String, Game> = BTreeMap::new();
    for (relative, store) in LIBRARY_FILES {
        for entry in entries(load_json(&root.join(relative))) {
            let app_name = text_field(&entry, &["app_name", "appName"]);
            let title = text_field(&entry, &["title", "name"]);
            if app_name.is_empty() || title.is_empty() {
                continue;
            }
            let mut game = Game::new(format!("heroic:{store}:{app_name}"), title, "heroic");
            game.installed = entry
                .get("is_installed")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
                || installed_ids.contains(&app_name);
            game.cover = text_field(&entry, &["art_square", "art_cover", "cover"]);
            game.launch_command = open_url_command(&format!(
                "heroic://launch?appName={app_name}&runner={}",
                runner_for(store)
            ));
            if !game.installed {
                game.install_command = install_command(&root, config, store, &app_name);
            }
            // Progresso só quando o Heroic grava algo legível;
            // sem percentual inventado.
            let status = text_field(&entry, &["status", "state"]).to_lowercase();
            let downloading = !game.installed
                && (status.contains("download") || status.contains("installing")
                    || ["is_downloading", "downloading", "is_installing"]
                        .iter()
                        .any(|k| entry.get(k).and_then(|v| v.as_bool()).unwrap_or(false)));
            if downloading {
                let raw = ["download_progress", "progress", "percent"]
                    .iter()
                    .find_map(|k| entry.get(k).and_then(|v| v.as_f64()));
                let percent = raw.map(|v| {
                    let scaled = if v <= 1.0 { v * 100.0 } else { v };
                    scaled.clamp(0.0, 100.0) as u8
                });
                game.set_activity(Activity::new("downloading", percent));
            }
            if game.installed {
                if let Some(path) = installed_paths.get(&app_name) {
                    game.local_path = path.clone();
                }
                game.uninstall_command = uninstall_command(&root, store, &app_name);
                game.size_bytes = installed_sizes.get(&app_name).copied().or_else(|| {
                    ["install_size", "size", "disk_size"]
                        .iter()
                        .find_map(|k| entry.get(k).and_then(|v| v.as_u64()))
                });
            }
            game.platform = store.to_uppercase();
            games.insert(app_name, game);
        }
    }
    let mut games: Vec<Game> = games.into_values().collect();
    sort_by_title(&mut games);
    games
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runner_por_loja() {
        assert_eq!(runner_for("epic"), "legendary");
        assert_eq!(runner_for("gog"), "gog");
        assert_eq!(runner_for("amazon"), "nile");
    }

    #[test]
    fn sem_legendary_instala_abrindo_o_heroic() {
        let config = Config::default();
        let root = std::path::Path::new("/nao/existe/heroic");
        let command = install_command(root, &config, "gog", "12345");
        assert!(command.join(" ").contains("heroic://launch?appName=12345&runner=gog"));
    }

    #[test]
    fn com_legendary_presente_baixa_por_ele() {
        let root = std::env::temp_dir().join(format!("nexoplay-heroic-{}", std::process::id()));
        let tools = root.join("tools/legendary");
        std::fs::create_dir_all(&tools).unwrap();
        std::fs::write(tools.join("legendary"), b"bin").unwrap();
        let config = Config::default();
        let command = install_command(&root, &config, "epic", "abc123");
        let joined = command.join(" ");
        assert!(joined.contains("legendary"), "{joined}");
        assert!(joined.contains("install abc123"), "{joined}");
        assert!(joined.contains("--base-path"), "{joined}");
        let _ = std::fs::remove_dir_all(&root);
    }
}
