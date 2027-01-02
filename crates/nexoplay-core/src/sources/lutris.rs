//! Fonte Lutris (Ubisoft Connect e demais serviços integrados).
//!
//! Lê o banco SQLite local `pga.db` em modo somente leitura. Jogos
//! sincronizados aparecem mesmo sem instalação. A abertura usa o URI
//! `lutris:rungame/<slug>` do próprio Lutris e, quando o banco local
//! conhece o instalador, a instalação usa `lutris:install/<slug>`.
//! Lutris é Linux; nos
//! demais sistemas o arquivo não existe e a fonte fica vazia.

use crate::config::Config;
use crate::models::{sort_by_title, Game};

pub fn discover(config: &Config) -> Vec<Game> {
    let db_path = config.expand(&config.lutris_path).join("pga.db");
    if !db_path.is_file() {
        return Vec::new();
    }
    let Ok(connection) = rusqlite::Connection::open_with_flags(
        &db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    ) else {
        return Vec::new();
    };
    // installer_slug existe nas versões atuais; sem ele, cai para
    // a consulta básica e a instalação fica só pelo Lutris.
    let with_installer = connection.prepare(
        "SELECT name, slug, installed, runner, playtime, lastplayed, installer_slug \
         FROM games WHERE name IS NOT NULL AND slug IS NOT NULL",
    );
    let mut statement = match with_installer {
        Ok(statement) => statement,
        Err(_) => match connection.prepare(
            "SELECT name, slug, installed, runner, playtime, lastplayed, NULL \
             FROM games WHERE name IS NOT NULL AND slug IS NOT NULL",
        ) {
            Ok(statement) => statement,
            Err(_) => return Vec::new(),
        },
    };
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, Option<i64>>(2)?,
            row.get::<_, Option<String>>(3)?,
            row.get::<_, Option<f64>>(4)?,
            row.get::<_, Option<i64>>(5)?,
            row.get::<_, Option<String>>(6)?,
        ))
    });
    let Ok(rows) = rows else {
        return Vec::new();
    };
    let mut games = Vec::new();
    for row in rows.flatten() {
        let (name, slug, installed, runner, playtime, lastplayed, installer_slug) = row;
        let mut game = Game::new(format!("lutris:{slug}"), name, "lutris");
        game.installed = installed.unwrap_or(0) != 0;
        game.launch_command = vec!["lutris".to_string(), format!("lutris:rungame/{slug}")];
        if !game.installed {
            if let Some(installer) = installer_slug.filter(|s| !s.trim().is_empty()) {
                game.install_command =
                    vec!["lutris".to_string(), format!("lutris:install/{installer}")];
            }
        }
        if game.installed {
            // Sem URI de desinstalação documentada no Lutris:
            // reserva honesta é abrir o Lutris para confirmar lá.
            game.uninstall_command = vec!["lutris".to_string()];
        }
        game.playtime_minutes = (playtime.unwrap_or(0.0) * 60.0) as i64;
        game.last_played = lastplayed.unwrap_or(0);
        game.platform = runner.unwrap_or_else(|| "Lutris".to_string());
        games.push(game);
    }
    sort_by_title(&mut games);
    games
}
