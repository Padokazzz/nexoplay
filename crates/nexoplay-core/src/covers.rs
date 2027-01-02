//! Capas locais de ROMs, sem rede e sem chave de API.
//!
//! A arte que já existe na máquina é reaproveitada: mídia baixada do
//! EmuDeck/EmulationStation-DE (`downloaded_media/<sistema>/covers`
//! e afins), pastas `media`/`images` ao lado das ROMs,
//! `metadata.pegasus.txt` (Pegasus), `gamelist.xml`
//! (EmulationStation) e a grade da Steam
//! (`userdata/*/config/grid`, casando pelo título). O casamento é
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
}

impl CoverIndex {
    pub fn find(&self, rom_path: &Path, title: &str) -> Option<PathBuf> {
        let stem = rom_path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        for key in [normalize_name(&stem), normalize_name(title)] {
            if key.is_empty() {
                continue;
            }
            if let Some(path) = self.explicit.get(&key).or_else(|| self.by_name.get(&key)) {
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

/// Grade da Steam (`userdata/*/config/grid`): imagens nomeadas pelo
/// título (artes do Steam ROM Manager e personalizadas) casam pelo
/// nome normalizado, igual às pastas de mídia.
fn add_steam_grid(index: &mut CoverIndex, steam_root: &Path) {
    let userdata = steam_root.join("userdata");
    let Ok(read_dir) = std::fs::read_dir(&userdata) else {
        return;
    };
    let mut users: Vec<PathBuf> = read_dir.flatten().map(|e| e.path()).collect();
    users.sort();
    for user in users {
        index.add_dir(&user.join("config/grid"));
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
        add_steam_grid(&mut index, steam_root);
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
