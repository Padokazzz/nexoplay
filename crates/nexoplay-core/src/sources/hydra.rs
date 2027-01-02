//! Fonte Hydra.
//!
//! O Hydra não publica uma API oficial para lançadores de terceiros,
//! então a integração lê os dados locais dele de forma tolerante:
//! arquivos JSON sob o diretório do Hydra são varridos em busca de
//! entradas com título e identificador, e downloads concluídos marcam
//! o jogo como instalado. Se o Hydra mudar o formato interno, esta é
//! a única fonte que pode precisar de ajuste. A abertura delega ao
//! executável `hydra` quando presente.

use crate::config::Config;
use crate::models::{sort_by_title, Activity, Game};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const MAX_FILES: usize = 200;
const MAX_BYTES: u64 = 8 * 1024 * 1024;

fn walk(node: &serde_json::Value, found: &mut Vec<serde_json::Value>) {
    match node {
        serde_json::Value::Object(map) => {
            let title = map.get("title").or_else(|| map.get("name"));
            let object_id = map
                .get("objectId")
                .or_else(|| map.get("object_id"))
                .or_else(|| map.get("id"));
            if let (Some(serde_json::Value::String(_)), Some(_)) = (title, object_id) {
                found.push(node.clone());
            }
            for value in map.values() {
                walk(value, found);
            }
        }
        serde_json::Value::Array(list) => {
            for item in list {
                walk(item, found);
            }
        }
        _ => {}
    }
}

fn json_files(root: &Path, out: &mut Vec<PathBuf>) {
    let Ok(read_dir) = std::fs::read_dir(root) else {
        return;
    };
    let mut entries: Vec<PathBuf> = read_dir.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            json_files(&path, out);
        } else if path.extension().map(|e| e == "json").unwrap_or(false) {
            out.push(path);
        }
    }
}

pub fn discover(config: &Config) -> Vec<Game> {
    let root = config.expand(&config.hydra_path);
    if !root.is_dir() {
        return Vec::new();
    }
    let mut files = Vec::new();
    json_files(&root, &mut files);

    let mut games: BTreeMap<String, Game> = BTreeMap::new();
    let mut scanned = 0;
    for path in files {
        if scanned >= MAX_FILES {
            break;
        }
        let Ok(metadata) = std::fs::metadata(&path) else {
            continue;
        };
        if metadata.len() > MAX_BYTES {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(payload) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        scanned += 1;
        let mut entries = Vec::new();
        walk(&payload, &mut entries);
        for entry in entries {
            let title = super::text_field(&entry, &["title", "name"]);
            let object_id = super::text_field(&entry, &["objectId", "object_id", "id"]);
            if title.is_empty() || object_id.is_empty() {
                continue;
            }
            let downloaded = entry
                .get("downloaded")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
                || entry
                    .get("isDownloaded")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false)
                || entry
                    .get("executablePath")
                    .map(|v| !v.is_null() && v.as_str() != Some(""))
                    .unwrap_or(false);
            let downloading = ["isDownloading", "downloading"]
                .iter()
                .any(|k| entry.get(k).and_then(|v| v.as_bool()).unwrap_or(false));
            if let Some(existing) = games.get_mut(&object_id) {
                existing.installed = existing.installed || downloaded;
                let exe = super::text_field(&entry, &["executablePath"]);
                if existing.local_path.is_empty() && !exe.is_empty() {
                    existing.local_path = exe;
                }
                if downloading && !existing.installed {
                    existing.set_activity(Activity::new("downloading", None));
                }
                continue;
            }
            let mut game = Game::new(format!("hydra:{object_id}"), title, "hydra");
            game.installed = downloaded;
            if downloading && !downloaded {
                let raw = ["downloadProgress", "progress", "percent"]
                    .iter()
                    .find_map(|k| entry.get(k).and_then(|v| v.as_f64()));
                let percent = raw.map(|v| {
                    let scaled = if v <= 1.0 { v * 100.0 } else { v };
                    scaled.clamp(0.0, 100.0) as u8
                });
                game.set_activity(Activity::new("downloading", percent));
            }
            // Sem instalador conhecido: baixar é pelo próprio Hydra,
            // a ação primária abre o lançador e o retorno diz isso.
            game.cover = super::text_field(&entry, &["coverImageUrl", "cover"]);
            game.launch_command = vec![
                "hydra".to_string(),
                "--launch".to_string(),
                object_id.clone(),
            ];
            game.local_path = super::text_field(&entry, &["executablePath"]);
            if game.installed {
                game.uninstall_command = vec!["hydra".to_string()];
                game.size_bytes = ["size", "downloadSize", "fileSize"]
                    .iter()
                    .find_map(|k| entry.get(k).and_then(|v| v.as_u64()));
            }
            game.platform = "Hydra".to_string();
            games.insert(object_id, game);
        }
    }
    let mut games: Vec<Game> = games.into_values().collect();
    sort_by_title(&mut games);
    games
}
