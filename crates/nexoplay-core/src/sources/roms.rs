//! Fonte ROMs/ISOs (pastas do EmuDeck ou qualquer pasta do usuário).
//!
//! Cada subpasta de um diretório de ROMs é tratada como um console
//! (`ps2`, `gc`, `snes`...), seguindo a convenção do EmuDeck.
//! O comando do emulador é configurável por console nas Ajustes,
//! com o marcador `{rom}` substituído pelo caminho do arquivo.

use crate::config::{home_dir, Config};
use crate::covers::{index_for_console, CoverIndex};
use crate::models::{sort_by_title, Game};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

const EXTENSIONS: [&str; 30] = [
    "iso", "chd", "cso", "wbfs", "rvz", "gcm", "nkit", "sfc", "smc", "nes", "gba", "gbc",
    "gb", "nds", "3ds", "n64", "z64", "v64", "md", "gen", "sms", "gg", "pce", "cue", "bin",
    "pbp", "zip", "7z", "xiso", "wad",
];

pub fn console_label(console: &str) -> String {
    match console {
        "ps2" => "PlayStation 2".to_string(),
        "psx" => "PlayStation".to_string(),
        "psp" => "PSP".to_string(),
        "gc" => "GameCube".to_string(),
        "wii" => "Wii".to_string(),
        "snes" => "Super Nintendo".to_string(),
        "nes" => "NES".to_string(),
        "gba" => "Game Boy Advance".to_string(),
        "nds" => "Nintendo DS".to_string(),
        "n64" => "Nintendo 64".to_string(),
        "megadrive" | "genesis" => "Mega Drive".to_string(),
        other => other.to_uppercase(),
    }
}

/// Título a partir do nome do arquivo, sem marcadores de região/versão.
pub fn title_from_filename(path: &Path) -> String {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut title = stem.clone();
    for marker in [" (", " ["] {
        if let Some(index) = title.find(marker) {
            title.truncate(index);
        }
    }
    let title = title.replace('_', " ").trim().to_string();
    if title.is_empty() {
        stem
    } else {
        title
    }
}

/// Divide um comando em argumentos respeitando aspas simples/duplas.
pub fn split_command(template: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    for ch in template.chars() {
        match quote {
            Some(q) if ch == q => quote = None,
            Some(_) => current.push(ch),
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None if ch.is_whitespace() => {
                if !current.is_empty() {
                    parts.push(std::mem::take(&mut current));
                }
            }
            None => current.push(ch),
        }
    }
    if !current.is_empty() {
        parts.push(current);
    }
    parts
}

fn collect_files(root: &Path, out: &mut Vec<PathBuf>) {
    let Ok(read_dir) = std::fs::read_dir(root) else {
        return;
    };
    let mut entries: Vec<PathBuf> = read_dir.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect_files(&path, out);
        } else {
            out.push(path);
        }
    }
}

pub fn discover(config: &Config) -> Vec<Game> {
    let mut games = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    // Índice de capas locais por (pasta de ROMs, console), montado
    // uma vez por console: mídia do EmuDeck/ES-DE, pastas ao lado
    // das ROMs, Pegasus, gamelist e grade da Steam.
    let home = home_dir();
    let steam_root = config.expand(&config.steam_path);
    let mut cover_indexes: HashMap<(PathBuf, String), CoverIndex> = HashMap::new();
    for directory in &config.rom_dirs {
        let root = config.expand(directory);
        if !root.is_dir() {
            continue;
        }
        let root_name = root
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let mut files = Vec::new();
        collect_files(&root, &mut files);
        for path in files {
            let extension = path
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if !EXTENSIONS.contains(&extension.as_str()) {
                continue;
            }
            let mut console = path
                .parent()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if console == root_name {
                console = "default".to_string();
            }
            let key = path.to_string_lossy().to_string();
            if !seen.insert(key) {
                continue;
            }
            let template = config
                .emulator_commands
                .get(&console)
                .or_else(|| config.emulator_commands.get("default"))
                .cloned()
                .unwrap_or_else(|| "retroarch -L {rom}".to_string());
            let command: Vec<String> = split_command(&template)
                .into_iter()
                .map(|part| part.replace("{rom}", &path.to_string_lossy()))
                .collect();
            let file_name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            let mut game = Game::new(
                format!("roms:{console}:{file_name}"),
                title_from_filename(&path),
                "roms",
            );
            game.installed = true;
            game.launch_command = command;
            game.local_path = path.to_string_lossy().to_string();
            game.size_bytes = std::fs::metadata(&path).ok().map(|m| m.len());
            game.platform = console_label(&console);
            let index = cover_indexes
                .entry((root.clone(), console.clone()))
                .or_insert_with(|| {
                    index_for_console(&root, &console, &home, Some(&steam_root))
                });
            if let Some(cover) = index.find(&path, &game.title) {
                game.cover_path = cover.to_string_lossy().to_string();
            }
            games.push(game);
        }
    }
    sort_by_title(&mut games);
    games
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titulo_sem_marcadores() {
        assert_eq!(
            title_from_filename(Path::new("God_of_War_II (USA).iso")),
            "God of War II"
        );
        assert_eq!(title_from_filename(Path::new("Chrono Trigger [BR].sfc")), "Chrono Trigger");
    }

    #[test]
    fn split_respeita_aspas() {
        assert_eq!(
            split_command("pcsx2-qt \"{rom}\""),
            vec!["pcsx2-qt".to_string(), "{rom}".to_string()]
        );
    }
}
