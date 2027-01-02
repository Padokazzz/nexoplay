//! Abertura e instalação de jogos.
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
    spawn(&game.launch_command, &format!("Abrindo '{}'...", game.title), &game.title)
}

fn spawn(argv: &[String], success: &str, title: &str) -> LaunchResult {
    let command = argv.join(" ");
    let mut cmd = std::process::Command::new(&argv[0]);
    cmd.args(&argv[1..])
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
            message: success.to_string(),
            command,
        },
        Err(error) => LaunchResult {
            ok: false,
            simulated: false,
            message: format!("Não consegui executar para '{title}': {error}"),
            command,
        },
    }
}

/// Mensagem honesta de onde o download acontece, por fonte/meio.
fn install_message(game: &Game) -> String {
    let joined = game.install_command.join(" ");
    if joined.contains("steam://install/") {
        format!("Baixando '{}' pela Steam. Sincronize para atualizar o estado.", game.title)
    } else if joined.contains("legendary") {
        format!("Baixando '{}' pelo Heroic (legendary). Sincronize para atualizar o estado.", game.title)
    } else if joined.contains("heroic://") {
        format!("Abrindo o Heroic para instalar '{}': confirme por lá e depois sincronize.", game.title)
    } else if joined.contains("lutris:install/") {
        format!("Instalando '{}' pelo Lutris. Sincronize para atualizar o estado.", game.title)
    } else {
        format!("Baixando '{}'. Sincronize para atualizar o estado.", game.title)
    }
}

/// Pede a instalação pelo `id` (a interface nunca manda comando).
/// O download em si acontece na loja/lançador da fonte; aqui só
/// disparamos o meio que ela oferece.
pub fn install(game: &Game) -> LaunchResult {
    let command = game.install_command.join(" ");
    if game.id.starts_with("demo:") {
        return LaunchResult {
            ok: true,
            simulated: true,
            message: format!("Demonstração: '{}' seria baixado agora.", game.title),
            command,
        };
    }
    if game.installed || game.source == "roms" {
        return LaunchResult {
            ok: true,
            simulated: false,
            message: format!("'{}' já está instalado.", game.title),
            command,
        };
    }
    if game.downloading {
        return LaunchResult {
            ok: true,
            simulated: false,
            message: format!("'{}' já está baixando. Sincronize para atualizar.", game.title),
            command,
        };
    }
    if game.install_command.is_empty() {
        let onde = match game.source.as_str() {
            "lutris" => "pelo Lutris",
            "hydra" => "pelo Hydra",
            "heroic" => "pelo Heroic",
            _ => "pelo lançador da fonte",
        };
        return LaunchResult {
            ok: false,
            simulated: false,
            message: format!("A instalação de '{}' é feita {onde}; não há instalador conhecido aqui.", game.title),
            command,
        };
    }
    if std::env::var("NEXOPLAY_DRY_RUN").as_deref() == Ok("1") {
        return LaunchResult {
            ok: true,
            simulated: true,
            message: format!("Modo de teste: {}", install_message(game)),
            command,
        };
    }
    spawn(&game.install_command, &install_message(game), &game.title)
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
    fn instalar_steam_usa_protocolo_e_avisa() {
        let mut game = Game::new("steam:440", "TF2", "steam");
        game.install_command = vec!["xdg-open".into(), "steam://install/440".into()];
        std::env::set_var("NEXOPLAY_DRY_RUN", "1");
        let result = install(&game);
        std::env::remove_var("NEXOPLAY_DRY_RUN");
        assert!(result.ok && result.simulated);
        assert!(result.message.contains("pela Steam"), "{}", result.message);
        assert!(result.command.contains("steam://install/440"));
    }

    #[test]
    fn instalar_sem_instalador_e_honesto() {
        let game = Game::new("hydra:x", "X", "hydra");
        let result = install(&game);
        assert!(!result.ok);
        assert!(result.message.contains("pelo Hydra"), "{}", result.message);
    }

    #[test]
    fn instalar_ja_instalado_nao_dispara() {
        let mut game = Game::new("roms:snes:x", "X", "roms");
        game.installed = true;
        assert!(install(&game).message.contains("já está instalado"));
    }

    #[test]
    fn sem_comando_falha_com_mensagem() {
        let game = Game::new("steam:1", "Sem comando", "steam");
        let result = launch(&game);
        assert!(!result.ok);
    }
}
