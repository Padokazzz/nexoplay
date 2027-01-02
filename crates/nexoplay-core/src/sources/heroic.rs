//! Fonte Heroic Games Launcher (Epic, GOG e Amazon).
//!
//! Lê os JSONs locais do Heroic de forma tolerante: a biblioteca em
//! cache mostra também jogos não instalados, para navegar sem baixar.
//! A abertura usa o protocolo `heroic://launch` do próprio Heroic,
//! via abridor de URLs de cada sistema operacional.

use super::{entries, load_json, text_field};
use crate::config::Config;
use crate::models::{sort_by_title, Game};
use std::collections::{BTreeMap, HashSet};

/// (arquivo relativo, loja) conhecidos nas versões atuais do Heroic.
const LIBRARY_FILES: [(&str, &str); 3] = [
    ("store_cache/legendary_library.json", "epic"),
    ("store_cache/gog_library.json", "gog"),
    ("store_cache/nile_library.json", "amazon"),
];
const INSTALLED_FILES: [&str; 2] = [
    "legendaryConfig/legendary/installed.json",
    "gog_store/installed.json",
];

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
    for relative in INSTALLED_FILES {
        for entry in entries(load_json(&root.join(relative))) {
            let app_name = text_field(&entry, &["app_name", "appName"]);
            if !app_name.is_empty() {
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
                "heroic://launch?appName={app_name}&runner={store}"
            ));
            game.platform = store.to_uppercase();
            games.insert(app_name, game);
        }
    }
    let mut games: Vec<Game> = games.into_values().collect();
    sort_by_title(&mut games);
    games
}
