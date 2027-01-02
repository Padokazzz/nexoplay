//! Modelo de domínio compartilhado por todas as fontes de jogos.

use serde::Serialize;

/// Fontes conhecidas, na ordem em que aparecem na interface.
pub const SOURCES: [&str; 5] = ["steam", "heroic", "lutris", "hydra", "roms"];

/// Rótulo amigável de cada fonte.
pub fn source_label(source: &str) -> &str {
    match source {
        "steam" => "Steam",
        "heroic" => "Heroic · Epic/GOG",
        "lutris" => "Lutris · Ubisoft e outros",
        "hydra" => "Hydra",
        "roms" => "ROMs · EmuDeck",
        other => other,
    }
}

/// Um jogo descoberto em qualquer fonte.
///
/// `launch_command` é a lista de argumentos executada ao abrir o jogo.
/// Para jogos Steam o comando delega à própria Steam
/// (`steam -applaunch <appid>`), preservando Proton, overlay e
/// Steam Input. Nenhum comando vem da interface: ele é montado
/// somente no núcleo, a partir dos dados locais da fonte.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Game {
    pub id: String,
    pub title: String,
    pub source: String,
    pub installed: bool,
    /// Download em andamento, quando a fonte informa (ex.: Steam).
    pub downloading: bool,
    pub cover: String,
    /// Capa local no disco (ROMs). Nunca serializada: a interface
    /// pede a imagem pelo `id` e recebe uma data URI do núcleo.
    #[serde(skip)]
    pub cover_path: String,
    pub launch_command: Vec<String>,
    /// Comando de instalação montado pela fonte no núcleo. Nunca
    /// serializado: a interface só manda o `id`, como no launch.
    #[serde(skip)]
    pub install_command: Vec<String>,
    pub playtime_minutes: i64,
    pub last_played: i64,
    pub platform: String,
}

impl Game {
    pub fn new(id: impl Into<String>, title: impl Into<String>, source: &str) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            source: source.to_string(),
            installed: false,
            downloading: false,
            cover: String::new(),
            cover_path: String::new(),
            launch_command: Vec::new(),
            install_command: Vec::new(),
            playtime_minutes: 0,
            last_played: 0,
            platform: String::new(),
        }
    }

    /// Ação primária do detalhe, como num console: instalado (ou
    /// ROM local) joga; não instalado e instalável baixa e instala;
    /// baixando só informa; sem instalador conhecido, abre o
    /// lançador da fonte. Devolve (ação, rótulo, habilitado).
    pub fn primary_action(&self) -> (&'static str, &'static str, bool) {
        if self.downloading {
            ("downloading", "Baixando…", false)
        } else if self.installed || self.source == "roms" {
            ("play", "Jogar", true)
        } else if !self.install_command.is_empty() {
            ("install", "Baixar e instalar", true)
        } else if !self.launch_command.is_empty() {
            ("open_launcher", "Abrir no lançador", true)
        } else {
            ("none", "Indisponível", false)
        }
    }

    /// Representação enviada à interface, com rótulo e prévia do comando.
    pub fn to_json(&self) -> serde_json::Value {
        let mut value = serde_json::to_value(self).unwrap_or(serde_json::Value::Null);
        if let Some(map) = value.as_object_mut() {
            map.insert(
                "source_label".to_string(),
                serde_json::Value::String(source_label(&self.source).to_string()),
            );
            map.insert(
                "has_local_cover".to_string(),
                serde_json::Value::Bool(!self.cover_path.is_empty()),
            );
            let (action, label, enabled) = self.primary_action();
            map.insert("primary_action".to_string(), serde_json::Value::String(action.to_string()));
            map.insert("primary_label".to_string(), serde_json::Value::String(label.to_string()));
            map.insert("primary_enabled".to_string(), serde_json::Value::Bool(enabled));
            map.insert(
                "launch_preview".to_string(),
                serde_json::Value::String(self.launch_command.join(" ")),
            );
        }
        value
    }
}

/// Ordena por título sem diferenciar maiúsculas, como na v0.1.0.
pub fn sort_by_title(games: &mut [Game]) {
    games.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotulos_das_fontes() {
        assert_eq!(source_label("steam"), "Steam");
        assert_eq!(source_label("roms"), "ROMs · EmuDeck");
        assert_eq!(source_label("desconhecida"), "desconhecida");
    }

    #[test]
    fn acao_primaria_por_estado() {
        let mut game = Game::new("steam:440", "TF2", "steam");
        game.launch_command = vec!["steam".into()];
        assert_eq!(game.primary_action(), ("open_launcher", "Abrir no lançador", true));
        game.install_command = vec!["xdg-open".into(), "steam://install/440".into()];
        assert_eq!(game.primary_action(), ("install", "Baixar e instalar", true));
        game.downloading = true;
        assert_eq!(game.primary_action(), ("downloading", "Baixando…", false));
        game.downloading = false;
        game.installed = true;
        assert_eq!(game.primary_action(), ("play", "Jogar", true));
        let rom = Game::new("roms:snes:x", "X", "roms");
        assert_eq!(rom.primary_action().0, "play", "ROM local joga direto");
        let json = game.to_json();
        assert_eq!(json["primary_action"], "play");
        assert!(json.get("install_command").is_none(), "comando não vaza");
    }

    #[test]
    fn json_inclui_rotulo_e_previa_do_comando() {
        let mut game = Game::new("steam:440", "Team Fortress 2", "steam");
        game.launch_command = vec!["steam".into(), "-applaunch".into(), "440".into()];
        let json = game.to_json();
        assert_eq!(json["source_label"], "Steam");
        assert_eq!(json["launch_preview"], "steam -applaunch 440");
    }
}
