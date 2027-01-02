//! Capas locais de ROMs, sem rede e sem chave de API.
//!
//! A arte que já existe na máquina é reaproveitada: mídia baixada do
//! EmuDeck/EmulationStation-DE (`downloaded_media/<sistema>/covers`
//! e afins), pastas `media`/`images` ao lado das ROMs,
//! `metadata.pegasus.txt` (Pegasus), `gamelist.xml`
//! (EmulationStation) e a grade da Steam
//! (`userdata/*/config/grid`). Na grade, a arte dos atalhos que o
//! Steam ROM Manager cria é nomeada pelo appid do atalho, então o
//! `shortcuts.vdf` de cada usuário é lido para mapear
//! appid -> nome do jogo e caminho da ROM nas opções de lançamento;
//! imagens nomeadas pelo título também casam. O casamento é
//! pelo nome do arquivo da ROM sem extensão, tolerando marcadores de
//! região/versão e variações simples de separador/pontuação.
//!
//! A interface nunca recebe caminho de arquivo: ela pede a capa pelo
//! `id` do jogo e o núcleo devolve uma data URI (com limite de
//! tamanho), então não há leitura arbitrária de arquivos exposta.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Tamanho máximo de uma capa servida à interface.
pub const MAX_COVER_BYTES: u64 = 2 * 1024 * 1024;

const IMAGE_EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "webp", "gif", "bmp"];

/// Subpastas de mídia em ordem de preferência (capa antes de foto).
const MEDIA_SUBDIRS: [&str; 8] = [
    "covers",
    "box2dfront",
    "boxart",
    "boxfront",
    "images",
    "media",
    "screenshots",
    "titlescreens",
];

fn is_image(path: &Path) -> bool {
    path.extension()
        .map(|e| IMAGE_EXTENSIONS.contains(&e.to_string_lossy().to_lowercase().as_str()))
        .unwrap_or(false)
}

/// Normaliza um nome para casamento: minúsculas, sem marcadores de
/// região/versão entre parênteses/colchetes, separadores e pontuação
/// viram espaço, sufixos de mídia (`-image`, `_cover`...) saem.
pub fn normalize_name(name: &str) -> String {
    let mut base = name.to_string();
    for marker in [" (", " ["] {
        if let Some(index) = base.find(marker) {
            base.truncate(index);
        }
    }
    let mut words: Vec<String> = base
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .map(|w| w.to_string())
        .collect();
    while let Some(last) = words.last() {
        if ["image", "cover", "boxart", "front", "thumb", "thumbnail", "poster"]
            .contains(&last.as_str())
            && words.len() > 1
        {
            words.pop();
        } else {
            break;
        }
    }
    words.join(" ")
}

/// Índice nome-normalizado -> caminho da imagem, montado uma vez por
/// console. A primeira pasta na ordem de preferência vence.
#[derive(Debug, Default)]
pub struct CoverIndex {
    by_name: HashMap<String, PathBuf>,
    /// Casamentos explícitos (Pegasus/gamelist): nome normalizado da
    /// ROM ou do título -> imagem indicada nos metadados.
    explicit: HashMap<String, PathBuf>,
    /// Atalhos da Steam (Steam ROM Manager): caminho da ROM visto no
    /// `exe`/`LaunchOptions` do atalho, normalizado, -> arte da
    /// grade. O casamento é por sufixo de caminho, então caminho
    /// relativo ou com `~` também alcança a ROM.
    by_rom_path: Vec<(String, PathBuf)>,
    /// Atalhos da Steam: nome do arquivo da ROM (minúsculas) ->
    /// arte da grade, quando as opções só trazem o arquivo.
    by_rom_filename: HashMap<String, PathBuf>,
    /// Atalhos da Steam: `AppName` normalizado -> arte da grade
    /// nomeada pelo appid do atalho.
    by_shortcut_name: HashMap<String, PathBuf>,
}

/// Normaliza um caminho para casamento: sem aspas, barras normais,
/// minúsculas e sem barra final.
fn normalize_path_key(path: &str) -> String {
    path.trim()
        .trim_matches(|c| c == '"' || c == '\'')
        .replace('\\', "/")
        .to_lowercase()
        .trim_end_matches('/')
        .to_string()
}

impl CoverIndex {
    pub fn find(&self, rom_path: &Path, title: &str) -> Option<PathBuf> {
        let stem = rom_path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let keys = [normalize_name(&stem), normalize_name(title)];
        // Metadados explícitos dizem exatamente qual imagem é de
        // qual jogo; mandam primeiro.
        for key in &keys {
            if key.is_empty() {
                continue;
            }
            if let Some(path) = self.explicit.get(key) {
                if path.is_file() {
                    return Some(path.clone());
                }
            }
        }
        // Atalho da Steam apontando para esta ROM: casamento mais
        // forte que o nome, e desambigua o mesmo título em consoles
        // diferentes. Entre vários, o caminho mais longo (mais
        // específico) vence.
        let rom_key = normalize_path_key(&rom_path.to_string_lossy());
        let mut best: Option<&(String, PathBuf)> = None;
        for entry in &self.by_rom_path {
            let key = &entry.0;
            let matches = rom_key == *key
                || rom_key.ends_with(&format!("/{key}"))
                || key.ends_with(&format!("/{rom_key}"));
            if matches
                && entry.1.is_file()
                && best.map(|b| key.len() > b.0.len()).unwrap_or(true)
            {
                best = Some(entry);
            }
        }
        if let Some((_, path)) = best {
            return Some(path.clone());
        }
        if let Some(file_name) = rom_path.file_name() {
            if let Some(path) = self
                .by_rom_filename
                .get(&file_name.to_string_lossy().to_lowercase())
            {
                if path.is_file() {
                    return Some(path.clone());
                }
            }
        }
        // Arte da grade pelo nome do atalho, depois as pastas de
        // mídia casando pelo título.
        for key in &keys {
            if key.is_empty() {
                continue;
            }
            if let Some(path) = self
                .by_shortcut_name
                .get(key)
                .or_else(|| self.by_name.get(key))
            {
                if path.is_file() {
                    return Some(path.clone());
                }
            }
        }
        None
    }

    fn add_dir(&mut self, dir: &Path) {
        let Ok(read_dir) = std::fs::read_dir(dir) else {
            return;
        };
        let mut entries: Vec<PathBuf> = read_dir.flatten().map(|e| e.path()).collect();
        entries.sort();
        for path in entries {
            if !path.is_file() || !is_image(&path) {
                continue;
            }
            if let Some(stem) = path.file_stem() {
                let key = normalize_name(&stem.to_string_lossy());
                if !key.is_empty() {
                    self.by_name.entry(key).or_insert(path);
                }
            }
        }
    }

    fn add_media_root(&mut self, root: &Path) {
        // `root` pode ser a pasta do sistema (com subpastas covers/...)
        // ou já uma pasta de mídia com imagens soltas.
        for sub in MEDIA_SUBDIRS {
            self.add_dir(&root.join(sub));
        }
        self.add_dir(root);
    }
}

/// Pastas de mídia candidatas para um console, em ordem de
/// preferência, relativas à pasta de ROMs e ao HOME.
fn media_candidates(rom_root: &Path, console: &str, home: &Path) -> Vec<PathBuf> {
    let console_dir = rom_root.join(console);
    let mut candidates = Vec::new();
    // EmuDeck: ~/Emulation/tools/downloaded_media/<sistema>/...
    if let Some(parent) = rom_root.parent() {
        candidates.push(parent.join("tools/downloaded_media").join(console));
        candidates.push(parent.join("downloaded_media").join(console));
    }
    // Ao lado das ROMs.
    for name in ["media", "images", ".media", "covers", "boxart"] {
        candidates.push(console_dir.join(name));
    }
    candidates.push(rom_root.join("media").join(console));
    candidates.push(rom_root.join("images").join(console));
    candidates.push(console_dir.clone());
    // EmulationStation / ES-DE no HOME.
    for base in [
        home.join("ES-DE/downloaded_media"),
        home.join(".emulationstation/downloaded_media"),
        home.join(".config/emulationstation/downloaded_media"),
        home.join("Emulation/tools/downloaded_media"),
        home.join(".var/app/org.es_de.frontend/config/ES-DE/downloaded_media"),
    ] {
        candidates.push(base.join(console));
    }
    candidates
}

fn unescape_xml(text: &str) -> String {
    text.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

fn xml_tag(block: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = block.find(&open)? + open.len();
    let end = block[start..].find(&close)? + start;
    let value = unescape_xml(block[start..end].trim());
    if value.is_empty() {
        None
    } else {
        Some(value)
    }
}

/// `gamelist.xml` do EmulationStation: `<game>` com `<path>` da ROM
/// e `<image>`/`<thumbnail>` da arte, relativos ao arquivo.
fn add_gamelist(index: &mut CoverIndex, gamelist: &Path) {
    let Ok(text) = std::fs::read_to_string(gamelist) else {
        return;
    };
    let base = gamelist.parent().unwrap_or(Path::new(""));
    for block in text.split("<game>").skip(1) {
        let block = block.split("</game>").next().unwrap_or("");
        let image = xml_tag(block, "image").or_else(|| xml_tag(block, "thumbnail"));
        let Some(image) = image else { continue };
        let image_path = base.join(&image);
        if !is_image(&image_path) {
            continue;
        }
        for key_source in [xml_tag(block, "path"), xml_tag(block, "name")] {
            if let Some(value) = key_source {
                let stem = Path::new(&value)
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or(value);
                let key = normalize_name(&stem);
                if !key.is_empty() {
                    index.explicit.entry(key).or_insert_with(|| image_path.clone());
                }
            }
        }
    }
}

/// `metadata.pegasus.txt`: blocos `game:`/`file:` com
/// `asset.boxFront:` (ou `assets.boxFront:`) relativo ao arquivo.
fn add_pegasus_metadata(index: &mut CoverIndex, metadata: &Path) {
    let Ok(text) = std::fs::read_to_string(metadata) else {
        return;
    };
    let base = metadata.parent().unwrap_or(Path::new(""));
    let mut keys: Vec<String> = Vec::new();
    let mut flush = |keys: &mut Vec<String>, image: Option<PathBuf>| {
        if let Some(image) = image {
            for key in keys.drain(..) {
                index.explicit.entry(key).or_insert_with(|| image.clone());
            }
        } else {
            keys.clear();
        }
    };
    let mut image: Option<PathBuf> = None;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            flush(&mut keys, image.take());
            continue;
        }
        let Some((field, value)) = line.split_once(':') else {
            continue;
        };
        let field = field.trim().to_lowercase();
        let value = value.trim();
        match field.as_str() {
            "game" | "file" | "files" => {
                let stem = Path::new(value)
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| value.to_string());
                let key = normalize_name(&stem);
                if !key.is_empty() {
                    keys.push(key);
                }
            }
            "asset.boxfront" | "assets.boxfront" | "asset.box_front"
            | "assets.box_front" | "asset.cover" | "assets.cover" => {
                let candidate = base.join(value);
                if is_image(&candidate) {
                    image = Some(candidate);
                }
            }
            _ => {}
        }
    }
    flush(&mut keys, image.take());
}

/// Valor do VDF binário da Steam, só o que interessa aqui.
#[derive(Debug)]
enum VdfValue {
    Map(Vec<(String, VdfValue)>),
    Text(String),
    Int(u64),
}

impl VdfValue {
    fn get<'a>(&'a self, key: &str) -> Option<&'a VdfValue> {
        match self {
            VdfValue::Map(entries) => entries
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
                .map(|(_, v)| v),
            _ => None,
        }
    }

    fn as_text(&self) -> Option<&str> {
        match self {
            VdfValue::Text(text) => Some(text),
            _ => None,
        }
    }
}

/// Leitor tolerante do VDF binário (`shortcuts.vdf`): qualquer
/// truncamento, tipo desconhecido ou exagero de tamanho/depth
/// devolve `None` e o arquivo é ignorado, sem quebrar a biblioteca.
struct VdfReader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> VdfReader<'a> {
    fn read_u8(&mut self) -> Option<u8> {
        let byte = *self.bytes.get(self.pos)?;
        self.pos += 1;
        Some(byte)
    }

    fn read_bytes(&mut self, count: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(count)?;
        let slice = self.bytes.get(self.pos..end)?;
        self.pos = end;
        Some(slice)
    }

    fn read_cstr(&mut self) -> Option<String> {
        let start = self.pos;
        while *self.bytes.get(self.pos)? != 0 {
            self.pos += 1;
            if self.pos - start > 64 * 1024 {
                return None;
            }
        }
        let text = String::from_utf8_lossy(&self.bytes[start..self.pos]).to_string();
        self.pos += 1; // o \0
        Some(text)
    }

    fn read_wstring(&mut self) -> Option<String> {
        let mut units = Vec::new();
        loop {
            let pair = self.read_bytes(2)?;
            let unit = u16::from_le_bytes([pair[0], pair[1]]);
            if unit == 0 {
                break;
            }
            units.push(unit);
            if units.len() > 64 * 1024 {
                return None;
            }
        }
        Some(String::from_utf16_lossy(&units))
    }

    fn parse_map(&mut self, depth: usize) -> Option<Vec<(String, VdfValue)>> {
        if depth > 16 {
            return None;
        }
        let mut entries = Vec::new();
        loop {
            let kind = self.read_u8()?;
            if kind == 0x08 {
                return Some(entries);
            }
            let key = self.read_cstr()?;
            let value = match kind {
                0x00 => VdfValue::Map(self.parse_map(depth + 1)?),
                0x01 => VdfValue::Text(self.read_cstr()?),
                // int32 (o appid mora aqui, com sinal), float,
                // ponteiro e cor: 4 bytes.
                0x02 | 0x03 | 0x04 | 0x06 => {
                    let raw = self.read_bytes(4)?;
                    VdfValue::Int(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]) as u64)
                }
                0x05 => VdfValue::Text(self.read_wstring()?),
                // uint64/int64: 8 bytes.
                0x07 | 0x0a => {
                    let raw = self.read_bytes(8)?;
                    VdfValue::Int(u64::from_le_bytes([
                        raw[0], raw[1], raw[2], raw[3], raw[4], raw[5], raw[6], raw[7],
                    ]))
                }
                _ => return None,
            };
            entries.push((key, value));
            if entries.len() > 100_000 {
                return None;
            }
        }
    }
}

/// Um atalho não-Steam do `shortcuts.vdf`.
#[derive(Debug, Default)]
struct SteamShortcut {
    appid: u32,
    name: String,
    exe: String,
    launch_options: String,
}

/// CRC32 (IEEE) para reconstruir o appid quando o arquivo não o
/// traz: a Steam deriva o appid do atalho de `exe + AppName`.
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &byte in bytes {
        crc ^= byte as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn parse_shortcuts(bytes: &[u8]) -> Vec<SteamShortcut> {
    let mut reader = VdfReader { bytes, pos: 0 };
    // Alguns arquivos vêm sem o 0x08 final do mapa raiz; tenta de
    // novo com ele. Truncamento no meio de um campo continua
    // falhando, porque o 0x08 extra cai dentro do campo.
    let root = match reader.parse_map(0) {
        Some(root) => root,
        None => {
            let mut completed = bytes.to_vec();
            completed.push(0x08);
            let mut reader = VdfReader {
                bytes: &completed,
                pos: 0,
            };
            let Some(root) = reader.parse_map(0) else {
                return Vec::new();
            };
            root
        }
    };
    let root = VdfValue::Map(root);
    let Some(VdfValue::Map(shortcuts)) = root.get("shortcuts") else {
        return Vec::new();
    };
    let mut parsed = Vec::new();
    for (_, entry) in shortcuts {
        if !matches!(entry, VdfValue::Map(_)) {
            continue;
        }
        let mut shortcut = SteamShortcut {
            name: entry
                .get("AppName")
                .and_then(VdfValue::as_text)
                .unwrap_or_default()
                .to_string(),
            exe: entry
                .get("exe")
                .and_then(VdfValue::as_text)
                .unwrap_or_default()
                .to_string(),
            launch_options: entry
                .get("LaunchOptions")
                .and_then(VdfValue::as_text)
                .unwrap_or_default()
                .to_string(),
            ..SteamShortcut::default()
        };
        shortcut.appid = match entry.get("appid") {
            Some(VdfValue::Int(value)) => (*value & 0xffff_ffff) as u32,
            _ if !shortcut.exe.is_empty() && !shortcut.name.is_empty() => {
                crc32(format!("{}{}", shortcut.exe, shortcut.name).as_bytes()) | 0x8000_0000
            }
            _ => 0,
        };
        if shortcut.appid != 0 {
            parsed.push(shortcut);
        }
    }
    parsed
}

/// Caminhos citados num texto de lançamento (`exe`/`LaunchOptions`):
/// trechos entre aspas e palavras soltas que parecem caminho de
/// arquivo. O núcleo do emulador também aparece; ele simplesmente
/// não casa com nenhuma ROM.
fn path_candidates(text: &str) -> Vec<String> {
    let mut candidates = Vec::new();
    let mut push = |candidate: &str| {
        let candidate = candidate.trim().trim_matches(|c| c == '"' || c == '\'');
        if (candidate.contains('/') || candidate.contains('\\'))
            && Path::new(candidate)
                .file_name()
                .map(|n| n.to_string_lossy().contains('.'))
                .unwrap_or(false)
            && !candidates.iter().any(|c: &String| c == candidate)
        {
            candidates.push(candidate.to_string());
        }
    };
    for quote in ['"', '\''] {
        let mut rest = text;
        while let Some(start) = rest.find(quote) {
            let after = &rest[start + quote.len_utf8()..];
            let Some(end) = after.find(quote) else { break };
            push(&after[..end]);
            rest = &after[end + quote.len_utf8()..];
        }
    }
    for token in text.split_whitespace() {
        push(token.trim_matches(|c| c == ',' || c == ';'));
    }
    candidates
}

/// Arte da grade para um appid de atalho, na ordem de preferência
/// de capa: cápsula vertical (`<id>p`), cápsula horizontal
/// (`<id>`), hero e logo. O nome na grade usa o id de 64 bits do
/// atalho (`(appid << 32) | 0x02000000`); o de 32 bits também é
/// aceito, para grades antigas.
fn grid_art(files: &HashMap<String, PathBuf>, appid: u32) -> Option<PathBuf> {
    let ids = [((appid as u64) << 32) | 0x0200_0000, appid as u64];
    for id in ids {
        for suffix in ["p", "", "_hero", "_logo"] {
            for extension in IMAGE_EXTENSIONS {
                if let Some(path) = files.get(&format!("{id}{suffix}.{extension}")) {
                    return Some(path.clone());
                }
            }
        }
    }
    None
}

/// Grade da Steam (`userdata/*/config/grid`): imagens nomeadas pelo
/// título casam pelo nome normalizado, igual às pastas de mídia; e
/// a arte nomeada pelo appid dos atalhos (Steam ROM Manager) casa
/// pelo `AppName` e pelo caminho da ROM nas opções de lançamento,
/// lidos do `shortcuts.vdf` de cada usuário.
fn add_steam_grid(index: &mut CoverIndex, steam_root: &Path, home: &Path) {
    let userdata = steam_root.join("userdata");
    let Ok(read_dir) = std::fs::read_dir(&userdata) else {
        return;
    };
    let mut users: Vec<PathBuf> = read_dir.flatten().map(|e| e.path()).collect();
    users.sort();
    for user in users {
        let grid = user.join("config/grid");
        index.add_dir(&grid);

        // Nome do arquivo (minúsculas) -> caminho, para achar a
        // arte pelo appid sem reler a pasta a cada atalho.
        let mut files: HashMap<String, PathBuf> = HashMap::new();
        if let Ok(entries) = std::fs::read_dir(&grid) {
            let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
            paths.sort();
            for path in paths {
                if path.is_file() && is_image(&path) {
                    if let Some(name) = path.file_name() {
                        files
                            .entry(name.to_string_lossy().to_lowercase())
                            .or_insert(path);
                    }
                }
            }
        }
        if files.is_empty() {
            continue;
        }

        let Ok(bytes) = std::fs::read(user.join("config/shortcuts.vdf")) else {
            continue;
        };
        for shortcut in parse_shortcuts(&bytes) {
            let Some(art) = grid_art(&files, shortcut.appid) else {
                continue;
            };
            let name_key = normalize_name(&shortcut.name);
            if !name_key.is_empty() {
                index
                    .by_shortcut_name
                    .entry(name_key)
                    .or_insert_with(|| art.clone());
            }
            for text in [&shortcut.exe, &shortcut.launch_options] {
                for candidate in path_candidates(text) {
                    let expanded = if let Some(rest) = candidate.strip_prefix("~/") {
                        home.join(rest).to_string_lossy().to_string()
                    } else {
                        candidate
                    };
                    let key = normalize_path_key(&expanded);
                    if !key.is_empty()
                        && !index.by_rom_path.iter().any(|(k, _)| *k == key)
                    {
                        index.by_rom_path.push((key, art.clone()));
                    }
                    if let Some(file_name) = Path::new(&expanded).file_name() {
                        index
                            .by_rom_filename
                            .entry(file_name.to_string_lossy().to_lowercase())
                            .or_insert_with(|| art.clone());
                    }
                }
            }
        }
    }
}

/// Monta o índice de capas de um console a partir de todas as fontes
/// locais conhecidas. `steam_root` é opcional (grade da Steam).
pub fn index_for_console(
    rom_root: &Path,
    console: &str,
    home: &Path,
    steam_root: Option<&Path>,
) -> CoverIndex {
    let mut index = CoverIndex::default();
    let console_dir = rom_root.join(console);

    // Metadados explícitos primeiro: eles dizem exatamente qual
    // imagem é de qual jogo.
    for metadata in [
        console_dir.join("metadata.pegasus.txt"),
        rom_root.join("metadata.pegasus.txt"),
    ] {
        add_pegasus_metadata(&mut index, &metadata);
    }
    for gamelist in [
        console_dir.join("gamelist.xml"),
        rom_root.join("gamelist.xml"),
        home.join("ES-DE/gamelists").join(console).join("gamelist.xml"),
        home.join(".emulationstation/gamelists")
            .join(console)
            .join("gamelist.xml"),
    ] {
        add_gamelist(&mut index, &gamelist);
    }

    for candidate in media_candidates(rom_root, console, home) {
        index.add_media_root(&candidate);
    }
    if let Some(steam_root) = steam_root {
        add_steam_grid(&mut index, steam_root, home);
    }
    index
}

fn mime_for(path: &Path) -> Option<&'static str> {
    match path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .as_deref()
    {
        Some("png") => Some("image/png"),
        Some("jpg" | "jpeg") => Some("image/jpeg"),
        Some("webp") => Some("image/webp"),
        Some("gif") => Some("image/gif"),
        Some("bmp") => Some("image/bmp"),
        _ => None,
    }
}

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(BASE64[(n >> 18) as usize & 63] as char);
        out.push(BASE64[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            BASE64[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            BASE64[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// Lê a capa do disco e devolve como data URI para a interface.
/// Só imagens conhecidas e até [`MAX_COVER_BYTES`]; o caminho nunca
/// sai do núcleo.
pub fn cover_data_uri(path: &Path) -> Option<String> {
    let mime = mime_for(path)?;
    let metadata = std::fs::metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() == 0 || metadata.len() > MAX_COVER_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    Some(format!("data:{mime};base64,{}", base64_encode(&bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "nexoplay-covers-test-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(path: &Path, bytes: &[u8]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn normaliza_regiao_separadores_e_sufixo() {
        assert_eq!(normalize_name("Chrono Trigger (USA)"), "chrono trigger");
        assert_eq!(normalize_name("chrono-trigger_image"), "chrono trigger");
        assert_eq!(normalize_name("God_of_War_II [BR]"), "god of war ii");
        assert_eq!(normalize_name("F-Zero"), "f zero");
    }

    #[test]
    fn acha_capa_no_downloaded_media_do_emudeck() {
        let home = temp_dir("emudeck");
        let rom_root = home.join("Emulation/roms");
        write(&rom_root.join("snes/Chrono Trigger (USA).sfc"), b"rom");
        write(
            &home.join("Emulation/tools/downloaded_media/snes/covers/Chrono Trigger.png"),
            b"png",
        );
        write(
            &home.join("Emulation/tools/downloaded_media/snes/screenshots/Chrono Trigger.png"),
            b"shot",
        );
        let index = index_for_console(&rom_root, "snes", &home, None);
        let found = index
            .find(&rom_root.join("snes/Chrono Trigger (USA).sfc"), "Chrono Trigger")
            .expect("capa encontrada");
        assert!(found.to_string_lossy().contains("covers"), "{found:?}");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn acha_capa_em_media_ao_lado_das_roms() {
        let home = temp_dir("media");
        let rom_root = home.join("roms");
        write(&rom_root.join("gba/Mother 3.gba"), b"rom");
        write(&rom_root.join("gba/media/box2dfront/mother-3.jpg"), b"jpg");
        let index = index_for_console(&rom_root, "gba", &home, None);
        assert!(index
            .find(&rom_root.join("gba/Mother 3.gba"), "Mother 3")
            .is_some());
        assert!(index
            .find(&rom_root.join("gba/Sem Capa.gba"), "Sem Capa")
            .is_none());
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn pegasus_e_gamelist_mandam_no_casamento() {
        let home = temp_dir("meta");
        let rom_root = home.join("roms");
        write(&rom_root.join("snes/Jogo A.sfc"), b"rom");
        write(&rom_root.join("snes/Jogo B.sfc"), b"rom");
        write(&rom_root.join("snes/arte/a.png"), b"png");
        write(&rom_root.join("snes/arte/b.png"), b"png");
        write(
            &rom_root.join("snes/metadata.pegasus.txt"),
            b"game: Jogo A\nfile: Jogo A.sfc\nasset.boxFront: arte/a.png\n",
        );
        write(
            &rom_root.join("snes/gamelist.xml"),
            b"<gameList><game><path>./Jogo B.sfc</path><name>Jogo B</name>\
              <image>./arte/b.png</image></game></gameList>",
        );
        let index = index_for_console(&rom_root, "snes", &home, None);
        assert_eq!(
            index.find(&rom_root.join("snes/Jogo A.sfc"), "Jogo A"),
            Some(rom_root.join("snes/arte/a.png"))
        );
        assert_eq!(
            index.find(&rom_root.join("snes/Jogo B.sfc"), "Jogo B"),
            Some(rom_root.join("snes/arte/b.png"))
        );
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn grade_da_steam_casa_pelo_titulo() {
        let home = temp_dir("grid");
        let rom_root = home.join("roms");
        let steam = home.join("Steam");
        write(&rom_root.join("snes/Chrono Trigger.sfc"), b"rom");
        write(
            &steam.join("userdata/123/config/grid/Chrono Trigger.png"),
            b"png",
        );
        let index = index_for_console(&rom_root, "snes", &home, Some(&steam));
        assert!(index
            .find(&rom_root.join("snes/Chrono Trigger.sfc"), "Chrono Trigger")
            .is_some());
        let _ = std::fs::remove_dir_all(&home);
    }

    /// Monta um `shortcuts.vdf` binário de mentira, no formato que
    /// a Steam grava: mapas aninhados, `appid` int32 com sinal,
    /// textos com \0 e 0x08 fechando cada mapa.
    fn shortcuts_vdf(entries: &[(i32, &str, &str, &str)]) -> Vec<u8> {
        fn text(bytes: &mut Vec<u8>, key: &str, value: &str) {
            bytes.push(0x01);
            bytes.extend_from_slice(key.as_bytes());
            bytes.push(0);
            bytes.extend_from_slice(value.as_bytes());
            bytes.push(0);
        }
        let mut bytes = Vec::new();
        bytes.push(0x00);
        bytes.extend_from_slice(b"shortcuts\0");
        for (index, (appid, name, exe, options)) in entries.iter().enumerate() {
            bytes.push(0x00);
            bytes.extend_from_slice(index.to_string().as_bytes());
            bytes.push(0);
            bytes.push(0x02);
            bytes.extend_from_slice(b"appid\0");
            bytes.extend_from_slice(&appid.to_le_bytes());
            text(&mut bytes, "AppName", name);
            text(&mut bytes, "exe", exe);
            text(&mut bytes, "LaunchOptions", options);
            // Campos extras que a Steam grava, para o parser pular.
            bytes.push(0x02);
            bytes.extend_from_slice(b"IsHidden\0");
            bytes.extend_from_slice(&0i32.to_le_bytes());
            bytes.push(0x00);
            bytes.extend_from_slice(b"tags\0");
            text(&mut bytes, "0", "favorite");
            bytes.push(0x08);
            bytes.push(0x08);
        }
        bytes.push(0x08); // fecha "shortcuts"
        bytes.push(0x08); // fecha o mapa raiz
        bytes
    }

    /// Nome da arte na grade para um appid de atalho, como o Steam
    /// ROM Manager grava: id de 64 bits + sufixo.
    fn grid_name(appid: i32, suffix: &str) -> String {
        format!("{}{suffix}.png", ((appid as u32 as u64) << 32) | 0x0200_0000)
    }

    #[test]
    fn grade_da_steam_casa_atalho_pelo_nome() {
        let home = temp_dir("grid-atalho-nome");
        let rom_root = home.join("Emulation/roms");
        let steam = home.join(".local/share/Steam");
        write(&rom_root.join("snes/Chrono Trigger (USA).sfc"), b"rom");
        write(&rom_root.join("snes/Sem Arte.sfc"), b"rom");
        write(&rom_root.join("gba/Mother 3.gba"), b"rom");
        // appid com o bit alto ligado, como nos atalhos reais
        // (grade com nomes tipo 10004180779015340032.png).
        let chrono = 0x8ad5_fd6au32 as i32;
        let mother = 0x8afe_9708u32 as i32;
        let sem_arte = 0x9000_0001u32 as i32;
        let grid = steam.join("userdata/123/config/grid");
        // Cápsula vertical vence a horizontal.
        write(&grid.join(grid_name(chrono, "")), b"horizontal");
        write(&grid.join(grid_name(chrono, "p")), b"vertical");
        // Só hero: ainda serve de capa.
        write(&grid.join(grid_name(mother, "_hero")), b"hero");
        write(
            &steam.join("userdata/123/config/shortcuts.vdf"),
            &shortcuts_vdf(&[
                (chrono, "Chrono Trigger", "\"/usr/bin/retroarch\"", "-L core.so"),
                (mother, "Mother 3", "\"/usr/bin/retroarch\"", ""),
                (sem_arte, "Sem Arte", "\"/usr/bin/retroarch\"", ""),
            ]),
        );
        let index = index_for_console(&rom_root, "snes", &home, Some(&steam));
        assert_eq!(
            index.find(
                &rom_root.join("snes/Chrono Trigger (USA).sfc"),
                "Chrono Trigger"
            ),
            Some(grid.join(grid_name(chrono, "p")))
        );
        assert_eq!(
            index.find(&rom_root.join("gba/Mother 3.gba"), "Mother 3"),
            Some(grid.join(grid_name(mother, "_hero")))
        );
        // Atalho existe, mas sem arte na grade: sem capa, sem erro.
        assert!(index
            .find(&rom_root.join("snes/Sem Arte.sfc"), "Sem Arte")
            .is_none());
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn grade_da_steam_casa_atalho_pelo_caminho_da_rom() {
        let home = temp_dir("grid-atalho-caminho");
        let rom_root = home.join("Emulation/roms");
        let steam = home.join(".local/share/Steam");
        write(&rom_root.join("snes/Outro Jogo (USA).sfc"), b"rom");
        write(&rom_root.join("gba/Jogo Portatil.gba"), b"rom");
        let outro = 0x8b00_0001u32 as i32;
        let portatil = 0x8b00_0002u32 as i32;
        let grid = steam.join("userdata/456/config/grid");
        write(&grid.join(grid_name(outro, "p")), b"vertical");
        write(&grid.join(grid_name(portatil, "p")), b"vertical");
        // Nome do atalho não casa com o título da ROM; quem casa é
        // o caminho da ROM nas opções (absoluto num, com ~ no
        // outro, do jeito que o Steam ROM Manager grava).
        let options_outro = format!(
            "-L \"/home/x/.config/retroarch/cores/snes9x_libretro.so\" \"{}\"",
            rom_root.join("snes/Outro Jogo (USA).sfc").to_string_lossy()
        );
        write(
            &steam.join("userdata/456/config/shortcuts.vdf"),
            &shortcuts_vdf(&[
                (outro, "Nome Diferente", "\"/usr/bin/retroarch\"", &options_outro),
                (
                    portatil,
                    "Outro Nome",
                    "\"/usr/bin/retroarch\"",
                    "-L core.so \"~/Emulation/roms/gba/Jogo Portatil.gba\"",
                ),
            ]),
        );
        let index = index_for_console(&rom_root, "snes", &home, Some(&steam));
        assert_eq!(
            index.find(&rom_root.join("snes/Outro Jogo (USA).sfc"), "Outro Jogo"),
            Some(grid.join(grid_name(outro, "p")))
        );
        assert_eq!(
            index.find(&rom_root.join("gba/Jogo Portatil.gba"), "Jogo Portatil"),
            Some(grid.join(grid_name(portatil, "p")))
        );
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn shortcuts_vdf_corrompido_nao_quebra() {
        let home = temp_dir("grid-corrompido");
        let rom_root = home.join("roms");
        let steam = home.join("Steam");
        write(&rom_root.join("snes/Chrono Trigger.sfc"), b"rom");
        // Arte pelo título continua valendo mesmo com o vdf ruim.
        write(
            &steam.join("userdata/123/config/grid/Chrono Trigger.png"),
            b"png",
        );
        for garbage in [
            b"lixo qualquer sem formato".to_vec(),
            vec![0x00, b's', b'h'],
            shortcuts_vdf(&[(0x8ad5_fd6au32 as i32, "Chrono Trigger", "x", "")])
                .into_iter()
                .take(20)
                .collect(),
            Vec::new(),
        ] {
            write(&steam.join("userdata/123/config/shortcuts.vdf"), &garbage);
            let index = index_for_console(&rom_root, "snes", &home, Some(&steam));
            assert!(index
                .find(&rom_root.join("snes/Chrono Trigger.sfc"), "Chrono Trigger")
                .is_some());
        }
        assert!(parse_shortcuts(b"\xff\xff\xff").is_empty());
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn data_uri_com_limite_e_mime() {
        let dir = temp_dir("uri");
        let png = dir.join("capa.png");
        write(&png, b"\x89PNG");
        assert_eq!(
            cover_data_uri(&png).unwrap(),
            format!("data:image/png;base64,{}", base64_encode(b"\x89PNG"))
        );
        let txt = dir.join("capa.txt");
        write(&txt, b"texto");
        assert!(cover_data_uri(&txt).is_none());
        assert!(cover_data_uri(&dir.join("nada.png")).is_none());
        assert_eq!(base64_encode(b"Man"), "TWFu");
        assert_eq!(base64_encode(b"Ma"), "TWE=");
        assert_eq!(base64_encode(b"M"), "TQ==");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
