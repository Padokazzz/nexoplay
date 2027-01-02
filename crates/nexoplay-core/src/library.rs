//! Agrega todas as fontes em uma biblioteca única.

use crate::config::Config;
use crate::demo::demo_games;
use crate::models::{source_label, Activity, Game, SOURCES};
use std::collections::{BTreeMap, HashMap};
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
        let mut found = sources::discover_all(&self.config);
        // Lançador não é jogo: fora da biblioteca e do destaque,
        // salvo se selecionado nos ajustes.
        crate::models::retain_non_launchers(&mut found, self.config.show_launchers);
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
            crate::models::retain_non_launchers(&mut fresh, self.config.show_launchers);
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

    /// Cria uma coleção vazia (ou retorna o nome normalizado se já existir).
    pub fn create_collection(&mut self, name: &str) -> Result<String, String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("Informe um nome para a coleção.".to_string());
        }
        self.config
            .collections
            .entry(trimmed.to_string())
            .or_default();
        let _ = self.config.save();
        Ok(trimmed.to_string())
    }

    /// Remove uma coleção pelo nome.
    pub fn delete_collection(&mut self, name: &str) -> bool {
        let removed = self.config.collections.remove(name.trim()).is_some();
        if removed {
            let _ = self.config.save();
        }
        removed
    }

    /// Adiciona ou remove um jogo de uma coleção (criando-a se preciso).
    /// Devolve `true` se o jogo ficou na coleção, `false` se foi removido.
    pub fn toggle_collection_game(
        &mut self,
        name: &str,
        game_id: &str,
    ) -> Result<bool, String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("Informe o nome da coleção.".to_string());
        }
        if self.by_id(game_id).is_none() {
            return Err("Jogo não encontrado na biblioteca.".to_string());
        }
        let ids = self
            .config
            .collections
            .entry(trimmed.to_string())
            .or_default();
        let added = if let Some(pos) = ids.iter().position(|id| id == game_id) {
            ids.remove(pos);
            false
        } else {
            ids.push(game_id.to_string());
            true
        };
        let _ = self.config.save();
        Ok(added)
    }

    /// Indica se o caminho local de uma fonte foi detectado no disco.
    fn source_detected(&self, source: &str) -> bool {
        match source {
            "steam" => self.config.expand(&self.config.steam_path).is_dir(),
            "heroic" => self.config.expand(&self.config.heroic_path).is_dir(),
            "lutris" => self.config.expand(&self.config.lutris_path).is_dir(),
            "hydra" => self.config.expand(&self.config.hydra_path).is_dir(),
            "roms" => self
                .config
                .rom_dirs
                .iter()
                .any(|dir| self.config.expand(dir).is_dir()),
            _ => false,
        }
    }

    /// Registra uso real ao abrir um jogo (continuar jogando).
    pub fn record_play(&mut self, game_id: &str) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        self.config.play_history.insert(game_id.to_string(), now);
        *self.config.play_counts.entry(game_id.to_string()).or_insert(0) += 1;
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

    /// IDs mais jogados: horas informadas pela fonte mandam,
    /// aberturas reais pelo NexoPlay desempatam e contam para
    /// quem a fonte não informa horas (ROMs, Heroic...).
    pub fn most_played_ids(&self, limit: usize) -> Vec<String> {
        let mut scored: Vec<(&Game, i64)> = self
            .games
            .iter()
            // Destaque só de instalados (ROM local conta):
            // não instalado nunca aparece, mesmo com horas.
            .filter(|g| g.installed || g.source == "roms")
            .map(|g| {
                let opens = self.config.play_counts.get(&g.id).copied().unwrap_or(0) as i64;
                // Cada abertura vale 30 min de peso: uso real no
                // NexoPlay aparece sem atropelar horas de verdade.
                (g, g.playtime_minutes + opens * 30)
            })
            .filter(|(_, score)| *score > 0)
            .collect();
        scored.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then(b.0.last_played.cmp(&a.0.last_played))
                .then(a.0.title.to_lowercase().cmp(&b.0.title.to_lowercase()))
        });
        scored.into_iter().take(limit).map(|(g, _)| g.id.clone()).collect()
    }

    /// IDs favoritos, na ordem da biblioteca.
    pub fn favorite_ids(&self) -> Vec<String> {
        self.games.iter().filter(|g| g.favorite).map(|g| g.id.clone()).collect()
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
        crate::models::retain_non_launchers(&mut steam_games, self.config.show_launchers);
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
                    "detected": self.source_detected(source),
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
            "most_played": self.most_played_ids(12),
            "favorites": self.favorite_ids(),
            "collections": self.config.collections,
            "games": self.games.iter().map(|g| g.to_json()).collect::<Vec<_>>(),
        })
    }
}

/// Filtros combináveis da biblioteca (painel do botão Y):
/// fonte/loja, plataforma/console, só instalados, só favoritos,
/// só recentes e busca. Instalados + loja é o caso pedido:
/// "instalados da Steam" sem misturar as outras lojas.
#[derive(Debug, Default, Clone)]
pub struct LibraryFilter {
    pub source: Option<String>,
    pub platform: Option<String>,
    pub collection: Option<String>,
    pub installed_only: bool,
    pub favorites_only: bool,
    pub recent_only: bool,
    pub search: String,
}

pub fn filter_games<'a>(
    games: &'a [Game],
    filter: &LibraryFilter,
    recent_ids: &[String],
) -> Vec<&'a Game> {
    filter_games_with_collections(games, filter, recent_ids, &BTreeMap::new())
}

pub fn filter_games_with_collections<'a>(
    games: &'a [Game],
    filter: &LibraryFilter,
    recent_ids: &[String],
    collections: &BTreeMap<String, Vec<String>>,
) -> Vec<&'a Game> {
    let term = filter.search.trim().to_lowercase();
    let collection_ids = filter
        .collection
        .as_ref()
        .and_then(|name| collections.get(name));
    games
        .iter()
        .filter(|g| {
            if let Some(source) = &filter.source {
                if &g.source != source {
                    return false;
                }
            }
            if let Some(platform) = &filter.platform {
                if &g.platform != platform {
                    return false;
                }
            }
            if filter.collection.is_some() {
                match collection_ids {
                    Some(ids) if ids.contains(&g.id) => {}
                    _ => return false,
                }
            }
            if filter.installed_only && !g.installed {
                return false;
            }
            if filter.favorites_only && !g.favorite {
                return false;
            }
            if filter.recent_only && !recent_ids.contains(&g.id) {
                return false;
            }
            term.is_empty() || g.title.to_lowercase().contains(&term)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(id: &str, title: &str, source: &str, installed: bool) -> Game {
        let mut g = Game::new(id, title, source);
        g.installed = installed;
        g
    }

    #[test]
    fn instalados_filtra_por_loja() {
        let games = vec![
            game("steam:1", "A", "steam", true),
            game("steam:2", "B", "steam", false),
            game("heroic:1", "C", "heroic", true),
            game("roms:1", "D", "roms", true),
        ];
        let filter = LibraryFilter {
            source: Some("steam".into()),
            installed_only: true,
            ..Default::default()
        };
        let visible = filter_games(&games, &filter, &[]);
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].id, "steam:1");
        // Sem loja: todos os instalados, de qualquer fonte.
        let filter = LibraryFilter { installed_only: true, ..Default::default() };
        assert_eq!(filter_games(&games, &filter, &[]).len(), 3);
    }

    #[test]
    fn filtros_combinam_favoritos_plataforma_e_busca() {
        let mut a = game("roms:1", "Chrono Trigger", "roms", true);
        a.platform = "SNES".into();
        a.favorite = true;
        let mut b = game("roms:2", "Chrono Cross", "roms", true);
        b.platform = "PSX".into();
        b.favorite = true;
        let games = vec![a, b];
        let filter = LibraryFilter {
            platform: Some("SNES".into()),
            favorites_only: true,
            search: "chrono".into(),
            ..Default::default()
        };
        let visible = filter_games(&games, &filter, &[]);
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].title, "Chrono Trigger");
    }

    #[test]
    fn mais_jogados_horas_da_fonte_e_uso_real() {
        let mut config = Config::default();
        config.demo_mode = true;
        let mut library = Library::new(config);
        library.games = vec![
            game("steam:1", "Muito jogado", "steam", true),
            game("roms:1", "ROM querida", "roms", true),
            game("steam:2", "Nunca aberto", "steam", true),
        ];
        library.games[0].playtime_minutes = 600;
        library.config.play_counts.insert("roms:1".into(), 10);
        let ids = library.most_played_ids(12);
        assert_eq!(ids, vec!["steam:1", "roms:1"]);
        // Não instalado com muitas horas nunca entra no destaque.
        library.games[2].installed = false;
        library.games[2].playtime_minutes = 99999;
        assert!(!library.most_played_ids(12).contains(&"steam:2".to_string()));
        // Uso real pesado passa na frente de poucas horas.
        library.games[0].playtime_minutes = 60;
        assert_eq!(library.most_played_ids(12)[0], "roms:1");
    }

    #[test]
    fn colecoes_criam_alternam_filtram_e_removem() {
        let mut config = Config::default();
        config.demo_mode = true;
        let mut library = Library::new(config);
        library.games = vec![
            game("steam:1", "Portal", "steam", true),
            game("roms:1", "Chrono Trigger", "roms", true),
        ];

        assert_eq!(library.create_collection("  Clássicos  ").unwrap(), "Clássicos");
        assert!(library.create_collection("   ").is_err());

        let added = library
            .toggle_collection_game("Clássicos", "roms:1")
            .unwrap();
        assert!(added);
        assert!(library.toggle_collection_game("Clássicos", "nao:existe").is_err());

        let filter = LibraryFilter {
            collection: Some("Clássicos".into()),
            ..Default::default()
        };
        let visible = filter_games_with_collections(
            &library.games,
            &filter,
            &[],
            &library.config.collections,
        );
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].id, "roms:1");

        let removed = library
            .toggle_collection_game("Clássicos", "roms:1")
            .unwrap();
        assert!(!removed);
        assert!(library.delete_collection("Clássicos"));
        assert!(!library.delete_collection("Clássicos"));
    }
}
