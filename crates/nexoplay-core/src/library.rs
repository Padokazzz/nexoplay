//! Agrega todas as fontes em uma biblioteca única.

use crate::config::Config;
use crate::demo::demo_games;
use crate::models::{source_label, Game, SOURCES};
use crate::sources;

pub struct Library {
    pub config: Config,
    pub games: Vec<Game>,
    pub is_demo: bool,
}

impl Library {
    pub fn new(config: Config) -> Self {
        let mut library = Self {
            config,
            games: Vec::new(),
            is_demo: false,
        };
        library.refresh();
        library
    }

    pub fn refresh(&mut self) {
        let found = sources::discover_all(&self.config);
        self.is_demo = self.config.demo_mode || found.is_empty();
        self.games = if self.is_demo { demo_games() } else { found };
    }

    /// Substitui os jogos Steam pelos da biblioteca completa mesclada
    /// (usado pela casca do app após consultar a API Web, se houver conta).
    pub fn apply_steam_owned(&mut self, payload: &serde_json::Value) {
        let owned = sources::steam::parse_owned_games(payload);
        if owned.is_empty() {
            return;
        }
        let installed = sources::steam::installed_games(
            &self.config.expand(&self.config.steam_path),
        );
        let mut steam_games = sources::steam::merge(owned, installed);
        sources::steam::retain_visible(&mut steam_games, self.config.show_steam_tools);
        self.games.retain(|g| g.source != "steam");
        self.games.extend(steam_games);
        self.is_demo = self.config.demo_mode;
    }

    /// Capa local de um jogo como data URI, pedida pelo `id`.
    /// A interface nunca recebe caminho de arquivo.
    pub fn cover_data_uri(&self, game_id: &str) -> Option<String> {
        let game = self.by_id(game_id)?;
        if game.cover_path.is_empty() {
            return None;
        }
        crate::covers::cover_data_uri(std::path::Path::new(&game.cover_path))
    }

    pub fn by_id(&self, game_id: &str) -> Option<&Game> {
        self.games.iter().find(|g| g.id == game_id)
    }

    pub fn summary(&self) -> serde_json::Value {
        let per_source: Vec<serde_json::Value> = SOURCES
            .iter()
            .map(|source| {
                let games: Vec<&Game> =
                    self.games.iter().filter(|g| g.source == *source).collect();
                serde_json::json!({
                    "source": source,
                    "label": source_label(source),
                    "total": games.len(),
                    "installed": games.iter().filter(|g| g.installed).count(),
                })
            })
            .collect();
        serde_json::json!({
            "demo": self.is_demo,
            "total": self.games.len(),
            "installed": self.games.iter().filter(|g| g.installed).count(),
            "sources": per_source,
        })
    }

    /// Payload completo para a interface (mesmo formato da API v0.1.0).
    pub fn payload(&self) -> serde_json::Value {
        serde_json::json!({
            "summary": self.summary(),
            "games": self.games.iter().map(|g| g.to_json()).collect::<Vec<_>>(),
        })
    }
}
