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

/// Lançadores conhecidos que algumas fontes (principalmente o
/// Lutris) listam como se fossem jogos. Não são jogos: ficam fora
/// da biblioteca e do destaque, salvo se o usuário selecionar
/// "mostrar lançadores" nos ajustes. Casamento exato por nome/slug
/// normalizado, para não esconder jogo de verdade com nome parecido
/// (SteamWorld, Epic Mickey, "Origin: ..." continuam aparecendo).
const LAUNCHER_NAMES: [&str; 24] = [
    "ubisoft connect",
    "ubisoft connect launcher",
    "uplay",
    "epic games launcher",
    "epic games store",
    "ea app",
    "ea desktop",
    "origin",
    "battle net",
    "battlenet",
    "blizzard battle net",
    "gog galaxy",
    "gog galaxy 2 0",
    "heroic",
    "heroic games launcher",
    "lutris",
    "steam",
    "steam client",
    "rockstar games launcher",
    "xbox app",
    "microsoft store",
    "amazon games",
    "itch",
    "itch io app",
];

fn normalize_name(text: &str) -> String {
    let mut out = String::new();
    let mut last_space = true;
    for ch in text.chars() {
        if ch.is_alphanumeric() {
            out.extend(ch.to_lowercase());
            last_space = false;
        } else if !last_space {
            out.push(' ');
            last_space = true;
        }
    }
    out.trim().to_string()
}

/// Esta entrada é um lançador, não um jogo? Olha o título e o
/// slug embutido no id (ex.: `lutris:ubisoft-connect`).
pub fn is_launcher(game: &Game) -> bool {
    if game.source == "roms" {
        return false;
    }
    if LAUNCHER_NAMES.contains(&normalize_name(&game.title).as_str()) {
        return true;
    }
    let slug = game.id.splitn(2, ':').nth(1).unwrap_or("");
    // ROMs têm id com console no meio; lançador não é ROM.
    LAUNCHER_NAMES.contains(&normalize_name(slug).as_str())
}

/// Remove os lançadores da lista, salvo se `show_launchers`
/// estiver selecionado nos ajustes.
pub fn retain_non_launchers(games: &mut Vec<Game>, show_launchers: bool) {
    if show_launchers {
        return;
    }
    games.retain(|game| !is_launcher(game));
}

/// Atividade atual de um jogo, para feedback visual de console:
/// baixando, preparando shaders, abrindo, instalado ou erro.
/// `percent` só existe quando a fonte informa de verdade; nunca
/// é inventado. `label` já vem em português simples para a tela.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Activity {
    /// idle | downloading | preparing_shaders | launching | installed | error
    pub state: String,
    pub label: String,
    pub percent: Option<u8>,
    pub message: String,
}

impl Default for Activity {
    fn default() -> Self {
        Self {
            state: "idle".to_string(),
            label: String::new(),
            percent: None,
            message: String::new(),
        }
    }
}

impl Activity {
    pub fn new(state: &str, percent: Option<u8>) -> Self {
        let label = match state {
            "downloading" => match percent {
                Some(p) => format!("Baixando… {p}%"),
                None => "Baixando…".to_string(),
            },
            "preparing_shaders" => match percent {
                Some(p) => format!("Preparando shaders… {p}%"),
                None => "Preparando shaders…".to_string(),
            },
            "launching" => "Abrindo…".to_string(),
            "installed" => "Instalado".to_string(),
            "error" => "Algo deu errado".to_string(),
            _ => String::new(),
        };
        Self {
            state: state.to_string(),
            label,
            percent,
            message: String::new(),
        }
    }

    pub fn error(message: impl Into<String>) -> Self {
        let message = message.into();
        Self {
            state: "error".to_string(),
            label: message.clone(),
            percent: None,
            message,
        }
    }

    /// Há algo acontecendo agora (merece barra e acompanhamento)?
    pub fn is_active(&self) -> bool {
        matches!(
            self.state.as_str(),
            "downloading" | "preparing_shaders" | "launching"
        )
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
    /// Atividade atual (download, shaders, abrindo, erro...).
    pub activity: Activity,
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
    /// Tamanho ocupado, quando a fonte informa (bytes).
    pub size_bytes: Option<u64>,
    /// Favorito do usuário (persistido na config local).
    pub favorite: bool,
    /// Comando de desinstalação montado pela fonte. Nunca serializado.
    #[serde(skip)]
    pub uninstall_command: Vec<String>,
    /// Caminho local: arquivo da ROM, ou pasta de instalação
    /// (Steam/Heroic/Lutris/Hydra) para acompanhar o jogo aberto.
    /// Nunca serializado; apagar ROM só dentro das pastas de
    /// ROMs configuradas, com confirmação reforçada.
    #[serde(skip)]
    pub local_path: String,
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
            activity: Activity::default(),
            cover: String::new(),
            cover_path: String::new(),
            launch_command: Vec::new(),
            install_command: Vec::new(),
            size_bytes: None,
            favorite: false,
            uninstall_command: Vec::new(),
            local_path: String::new(),
            playtime_minutes: 0,
            last_played: 0,
            platform: String::new(),
        }
    }

    /// Define a atividade mantendo `downloading` em sincronia.
    pub fn set_activity(&mut self, activity: Activity) {
        self.downloading = activity.state == "downloading";
        self.activity = activity;
    }

    /// Atividade efetiva para a tela: sem atividade registrada,
    /// instalado vira o estado "installed".
    pub fn effective_activity(&self) -> Activity {
        if self.activity.state == "idle" && self.downloading {
            Activity::new("downloading", None)
        } else if self.activity.state == "idle" && (self.installed || self.source == "roms") {
            Activity::new("installed", None)
        } else {
            self.activity.clone()
        }
    }

    /// Ação primária do detalhe, como num console: instalado (ou
    /// ROM local) joga; não instalado e instalável baixa e instala;
    /// baixando/preparando/abrindo só informa o progresso; sem
    /// instalador conhecido, abre o lançador da fonte.
    /// Devolve (ação, rótulo, habilitado).
    pub fn primary_action(&self) -> (&'static str, String, bool) {
        let activity = self.effective_activity();
        if activity.is_active() {
            let action = match activity.state.as_str() {
                "downloading" => "downloading",
                "preparing_shaders" => "preparing_shaders",
                _ => "launching",
            };
            (action, activity.label, false)
        } else if self.installed || self.source == "roms" {
            ("play", "Jogar".to_string(), true)
        } else if !self.install_command.is_empty() {
            ("install", "Baixar e instalar".to_string(), true)
        } else if !self.launch_command.is_empty() {
            ("open_launcher", "Abrir no lançador".to_string(), true)
        } else {
            ("none", "Indisponível".to_string(), false)
        }
    }

    /// Dá para apagar/desinstalar pelo NexoPlay?
    pub fn can_uninstall(&self) -> bool {
        self.installed || self.source == "roms"
    }

    /// Tamanho legível ("12,4 GB"), quando a fonte informou.
    pub fn size_label(&self) -> Option<String> {
        let bytes = self.size_bytes?;
        let units = ["B", "KB", "MB", "GB", "TB"];
        let mut value = bytes as f64;
        let mut unit = 0;
        while value >= 1024.0 && unit < units.len() - 1 {
            value /= 1024.0;
            unit += 1;
        }
        Some(if unit == 0 {
            format!("{bytes} B")
        } else {
            format!("{:.1} {}", value, units[unit]).replace('.', ",")
        })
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
            map.insert(
                "activity".to_string(),
                serde_json::to_value(self.effective_activity())
                    .unwrap_or(serde_json::Value::Null),
            );
            let (action, label, enabled) = self.primary_action();
            map.insert("primary_action".to_string(), serde_json::Value::String(action.to_string()));
            map.insert("primary_label".to_string(), serde_json::Value::String(label.to_string()));
            map.insert("primary_enabled".to_string(), serde_json::Value::Bool(enabled));
            map.insert(
                "can_uninstall".to_string(),
                serde_json::Value::Bool(self.can_uninstall()),
            );
            map.insert(
                "size_label".to_string(),
                self.size_label()
                    .map(serde_json::Value::String)
                    .unwrap_or(serde_json::Value::Null),
            );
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
        assert_eq!(game.primary_action(), ("open_launcher", "Abrir no lançador".to_string(), true));
        game.install_command = vec!["xdg-open".into(), "steam://install/440".into()];
        assert_eq!(game.primary_action(), ("install", "Baixar e instalar".to_string(), true));
        game.downloading = true;
        assert_eq!(game.primary_action(), ("downloading", "Baixando…".to_string(), false));
        game.downloading = false;
        game.installed = true;
        assert_eq!(game.primary_action(), ("play", "Jogar".to_string(), true));
        let rom = Game::new("roms:snes:x", "X", "roms");
        assert_eq!(rom.primary_action().0, "play", "ROM local joga direto");
        let json = game.to_json();
        assert_eq!(json["primary_action"], "play");
        assert!(json.get("install_command").is_none(), "comando não vaza");
    }

    #[test]
    fn atividade_no_payload_e_na_acao_primaria() {
        let mut game = Game::new("steam:637650", "FINAL FANTASY XV", "steam");
        game.installed = true;
        game.set_activity(Activity::new("preparing_shaders", Some(49)));
        assert_eq!(
            game.primary_action(),
            ("preparing_shaders", "Preparando shaders… 49%".to_string(), false)
        );
        let json = game.to_json();
        assert_eq!(json["activity"]["state"], "preparing_shaders");
        assert_eq!(json["activity"]["percent"], 49);
        assert_eq!(json["activity"]["label"], "Preparando shaders… 49%");

        game.set_activity(Activity::new("downloading", Some(30)));
        assert!(game.downloading);
        assert_eq!(game.primary_action().1, "Baixando… 30%");

        game.set_activity(Activity::error("Sem espaço no disco para baixar."));
        assert!(!game.downloading);
        assert_eq!(game.to_json()["activity"]["state"], "error");
        // Erro não trava o jogo instalado: Jogar continua disponível.
        assert_eq!(game.primary_action().0, "play");
    }

    #[test]
    fn lancadores_fora_da_biblioteca_sem_esconder_jogo_parecido() {
        for (id, title, source) in [
            ("lutris:ubisoft-connect", "Ubisoft Connect", "lutris"),
            ("lutris:uplay", "Uplay", "lutris"),
            ("lutris:epic-games-launcher", "Epic Games Launcher", "lutris"),
            ("lutris:ea-app", "EA app", "lutris"),
            ("lutris:origin", "Origin", "lutris"),
            ("lutris:battlenet", "Battle.net", "lutris"),
            ("lutris:gog-galaxy", "GOG Galaxy", "lutris"),
            ("heroic:heroic", "Heroic", "heroic"),
            ("lutris:lutris", "Lutris", "lutris"),
            ("steam:steam", "Steam", "steam"),
            // Slug manda mesmo com título diferente.
            ("lutris:ubisoft-connect", "Ubisoft", "lutris"),
        ] {
            assert!(is_launcher(&Game::new(id, title, source)), "{title}");
        }
        for (id, title, source) in [
            ("steam:218620", "SteamWorld Dig", "steam"),
            ("heroic:epic-mickey", "Epic Mickey", "heroic"),
            ("lutris:assassins-creed", "Assassin's Creed", "lutris"),
            ("roms:snes:steam", "Steam", "roms"),
        ] {
            assert!(!is_launcher(&Game::new(id, title, source)), "{title}");
        }
        let mut games = vec![
            Game::new("lutris:ubisoft-connect", "Ubisoft Connect", "lutris"),
            Game::new("steam:440", "Team Fortress 2", "steam"),
        ];
        retain_non_launchers(&mut games, false);
        assert_eq!(games.len(), 1);
        let mut games = vec![Game::new("lutris:ubisoft-connect", "Ubisoft Connect", "lutris")];
        retain_non_launchers(&mut games, true);
        assert_eq!(games.len(), 1, "selecionado nos ajustes, aparece");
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
