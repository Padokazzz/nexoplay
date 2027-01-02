//! Abertura de jogos.
//!
//! A interface envia somente o `id` do jogo; o comando executado é o
//! que a fonte montou no núcleo a partir dos dados locais. Nenhum
//! comando arbitrário vindo da interface é executado. Jogos de
//! demonstração são apenas simulados.

use crate::models::Game;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct LaunchResult {
    pub ok: bool,
    pub simulated: bool,
    pub message: String,
    pub command: String,
}

pub fn launch(game: &Game) -> LaunchResult {
    let command = game.launch_command.join(" ");
    if game.id.starts_with("demo:") {
        return LaunchResult {
            ok: true,
            simulated: true,
            message: format!("Demonstração: '{}' seria aberto agora.", game.title),
            command,
        };
    }
    if game.launch_command.is_empty() {
        return LaunchResult {
            ok: false,
            simulated: false,
            message: "Este jogo não tem comando de abertura.".to_string(),
            command,
        };
    }
    if std::env::var("NEXOPLAY_DRY_RUN").as_deref() == Ok("1") {
        return LaunchResult {
            ok: true,
            simulated: true,
            message: format!("Modo de teste: '{}' seria aberto agora.", game.title),
            command,
        };
    }
    let mut cmd = std::process::Command::new(&game.launch_command[0]);
    cmd.args(&game.launch_command[1..])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    match cmd.spawn() {
        Ok(_) => LaunchResult {
            ok: true,
            simulated: false,
            message: format!("Abrindo '{}'...", game.title),
            command,
        },
        Err(error) => LaunchResult {
            ok: false,
            simulated: false,
            message: format!("Não consegui abrir '{}': {error}", game.title),
            command,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_e_simulado() {
        let mut game = Game::new("demo:0", "Hades II", "steam");
        game.launch_command = vec!["nexoplay-demo".to_string()];
        let result = launch(&game);
        assert!(result.ok && result.simulated);
    }

    #[test]
    fn sem_comando_falha_com_mensagem() {
        let game = Game::new("steam:1", "Sem comando", "steam");
        let result = launch(&game);
        assert!(!result.ok);
    }
}
