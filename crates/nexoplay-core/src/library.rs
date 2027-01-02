//! Agrega todas as fontes em uma biblioteca única.

use crate::config::Config;
use crate::demo::demo_games;
use crate::models::{source_label, Activity, Game, SOURCES};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use crate::sources;

pub struct Library {
    pub config: Config,
    pub games: Vec<Game>,
    pub is_demo: bool,
    /// Atividade otimista logo após Jogar/Baixar (id -> estado, quando),
    /// até a fonte confirmar (download/shaders) ou expirar.
    pending: HashMap<String, (String, Instant)>,
}

impl Library {
    pub fn new(config: Config) -> Self {
        let mut library = Self {
            config,
            games: Vec::new(),
            is_demo: false,
            pending: HashMap::new(),
        };
        library.refresh();
        library
    }

    pub fn refresh(&mut self) {
        let found = sources::discover_all(&self.config);
        self.is_demo = self.config.demo_mode || found.is_empty();
        self.games = if self.is_demo { demo_games() } else { found };
        self.apply_user_data();
        self.apply_pending();
    }

    /// Favoritos, histórico real de uso e ordenação escolhida.
    fn apply_user_data(&mut self) {
        for game in &mut self.games {
            game.favorite = self.config.favorites.contains(&game.id);
            if let Some(played) = self.config.play_history.get(&game.id) {
                game.last_played = game.last_played.max(*played);
            }
        }
        match self.config.sort_order.as_str() {
            "recent" => self.games.sort_by(|a, b| {
                b.last_played
                    .cmp(&a.last_played)
                    .then(a.title.to_lowercase().cmp(&b.title.to_lowercase()))
            }),
            "installed_first" => self.games.sort_by(|a, b| {
                b.installed
                    .cmp(&a.installed)
                    .then(a.title.to_lowercase().cmp(&b.title.to_lowercase()))
            }),
            _ => crate::models::sort_by_title(&mut self.games),
        }
    }

    /// Marca atividade imediata após Jogar ("Abrindo…") ou Baixar
    /// ("Baixando…"), para a tela responder na hora.
    pub fn mark_pending(&mut self, game_id: &str, state: &str) {
        self.pending
            .insert(game_id.to_string(), (state.to_string(), Instant::now()));
        self.apply_pending();
    }

    fn apply_pending(&mut self) {
        let now = Instant::now();
        self.pending.retain(|_, (state, since)| {
            let limit = if state == "launching" {
                Duration::from_secs(5 * 60)
            } else {
                Duration::from_secs(10 * 60)
            };
            now.duration_since(*since) < limit
        });
        for game in &mut self.games {
            if let Some((state, _)) = self.pending.get(&game.id) {
                // A fonte confirmando (download com %, shaders) manda
                // mais que o otimismo inicial.
                if !game.activity.is_active() {
                    game.set_activity(Activity::new(state, None));
                }
            }
        }
    }

    /// Atualização leve de progresso: relê Steam (manifestos e
    /// logs), Heroic, Lutris e Hydra sem reescanear as ROMs, e
    /// devolve só as atividades. É o polling da interface.
    pub fn refresh_activity(&mut self) -> serde_json::Value {
        if !self.is_demo {
            let mut fresh: Vec<Game> = Vec::new();
            for discover in [
                sources::steam::discover as fn(&Config) -> Vec<Game>,
                sources::heroic::discover,
                sources::lutris::discover,
                sources::hydra::discover,
            ] {
                if let Ok(mut games) =
                    std::panic::catch_unwind(|| discover(&self.config))
                {
                    fresh.append(&mut games);
                }
            }
            for updated in fresh {
                match self.games.iter_mut().find(|g| g.id == updated.id) {
                    Some(game) => {
                        game.installed = updated.installed;
                        game.size_bytes = updated.size_bytes.or(game.size_bytes);
                        game.set_activity(updated.activity);
                        if game.installed {
                            self.pending.remove(&game.id);
                        }
                    }
                    None => self.games.push(updated),
                }
            }
            self.apply_user_data();
        }
        self.apply_pending();
        self.activity_payload()
    }

    /// Atividades atuais, para a barra de progresso e o indicador.
    pub fn activity_payload(&self) -> serde_json::Value {
        let activities: Vec<serde_json::Value> = self
            .games
            .iter()
            .map(|game| {
                let (action, label, enabled) = game.primary_action();
                serde_json::json!({
                    "id": game.id,
                    "title": game.title,
                    "source": game.source,
                    "installed": game.installed,
                    "downloading": game.downloading,
                    "favorite": game.favorite,
                    "size_label": game.size_label(),
                    "can_uninstall": game.can_uninstall(),
                    "activity": game.effective_activity(),
                    "primary_action": action,
                    "primary_label": label,
                    "primary_enabled": enabled,
                })
            })
            .collect();
        let active = self
            .games
            .iter()
            .any(|g| g.effective_activity().is_active());
        serde_json::json!({ "active": active, "activities": activities })
    }

    /// Alterna favorito e persiste na config. Devolve o novo estado.
    pub fn toggle_favorite(&mut self, game_id: &str) -> bool {
        let favorite = if let Some(pos) =
            self.config.favorites.iter().position(|id| id == game_id)
        {
            self.config.favorites.remove(pos);
            false
        } else {
            self.config.favorites.push(game_id.to_string());
            true
        };
        let _ = self.config.save();
        self.apply_user_data();
        favorite
    }

    /// Registra uso real ao abrir um jogo (continuar jogando).
    pub fn record_play(&mut self, game_id: &str) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        self.config.play_history.insert(game_id.to_string(), now);
        let _ = self.config.save();
        self.apply_user_data();
    }

    /// IDs recentes (uso real + última vez da fonte), mais novo primeiro.
    pub fn recent_ids(&self, limit: usize) -> Vec<String> {
        let mut played: Vec<&Game> =
            self.games.iter().filter(|g| g.last_played > 0).collect();
        played.sort_by(|a, b| b.last_played.cmp(&a.last_played));
        played
            .into_iter()
            .take(limit)
            .map(|g| g.id.clone())
            .collect()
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
        self.apply_user_data();
        self.apply_pending();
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
            "recent": self.recent_ids(12),
            "games": self.games.iter().map(|g| g.to_json()).collect::<Vec<_>>(),
        })
    }
}
