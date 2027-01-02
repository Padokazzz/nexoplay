//! Biblioteca de demonstração.
//!
//! Usada quando nenhuma fonte real é encontrada (ou em modo demo),
//! para a pessoa testar a navegação imediatamente após instalar.
//! É sempre rotulada como demonstração na interface e nenhum comando
//! dela abre jogo algum: o lançador apenas registra a simulação.

use crate::models::Game;

const DEMO: [(&str, &str, bool, &str); 12] = [
    ("Hades II", "steam", true, "Steam"),
    ("Stardew Valley", "steam", true, "Steam"),
    ("Hollow Knight: Silksong", "steam", false, "Steam"),
    ("Cyberpunk 2077", "heroic", true, "GOG"),
    ("Alan Wake 2", "heroic", false, "EPIC"),
    ("Assassin's Creed Mirage", "lutris", false, "Ubisoft Connect"),
    ("Far Cry 6", "lutris", true, "Ubisoft Connect"),
    ("Red Dead Redemption 2", "hydra", false, "Hydra"),
    ("The Witcher 3: Wild Hunt", "hydra", true, "Hydra"),
    ("God of War II", "roms", true, "PlayStation 2"),
    ("The Legend of Zelda: The Wind Waker", "roms", true, "GameCube"),
    ("Chrono Trigger", "roms", true, "Super Nintendo"),
];

pub fn demo_games() -> Vec<Game> {
    DEMO.iter()
        .enumerate()
        .map(|(index, (title, source, installed, platform))| {
            let mut game = Game::new(format!("demo:{index}"), *title, source);
            game.installed = *installed;
            game.launch_command = vec!["nexoplay-demo".to_string(), title.to_string()];
            if !*installed {
                game.install_command =
                    vec!["nexoplay-demo".to_string(), "install".to_string(), title.to_string()];
            }
            game.platform = platform.to_string();
            game
        })
        .collect()
}
