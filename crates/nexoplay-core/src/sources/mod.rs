//! Fontes de jogos: cada uma lê os dados locais da sua loja e devolve
//! jogos no modelo comum. Uma fonte quebrada nunca derruba a central:
//! erros viram lista vazia.

pub mod heroic;
pub mod hydra;
pub mod lutris;
pub mod roms;
pub mod steam;

use crate::config::Config;
use crate::models::Game;

/// Descobre os jogos de todas as fontes, isolando falhas por fonte.
pub fn discover_all(config: &Config) -> Vec<Game> {
    let mut found = Vec::new();
    for discover in [
        steam::discover as fn(&Config) -> Vec<Game>,
        heroic::discover,
        lutris::discover,
        hydra::discover,
        roms::discover,
    ] {
        // catch_unwind: nem um panic numa fonte derruba a central.
        if let Ok(mut games) = std::panic::catch_unwind(|| discover(config)) {
            found.append(&mut games);
        }
    }
    found
}

/// Lê e interpreta um JSON local de forma tolerante.
pub(crate) fn load_json(path: &std::path::Path) -> Option<serde_json::Value> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

/// Extrai a lista de entradas de um JSON de biblioteca tolerante:
/// objeto com `library`, objeto de valores ou lista direta.
pub(crate) fn entries(payload: Option<serde_json::Value>) -> Vec<serde_json::Value> {
    match payload {
        Some(serde_json::Value::Object(map)) => {
            if let Some(serde_json::Value::Array(library)) = map.get("library") {
                return library
                    .iter()
                    .filter(|e| e.is_object())
                    .cloned()
                    .collect();
            }
            map.values().filter(|v| v.is_object()).cloned().collect()
        }
        Some(serde_json::Value::Array(list)) => {
            list.into_iter().filter(|e| e.is_object()).collect()
        }
        _ => Vec::new(),
    }
}

/// Primeiro campo de texto não vazio entre os nomes dados.
pub(crate) fn text_field(entry: &serde_json::Value, names: &[&str]) -> String {
    for name in names {
        if let Some(value) = entry.get(name) {
            if let Some(text) = value.as_str() {
                if !text.is_empty() {
                    return text.to_string();
                }
            } else if let Some(number) = value.as_i64() {
                return number.to_string();
            }
        }
    }
    String::new()
}
