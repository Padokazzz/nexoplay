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
    /// PID do processo lançado, para acompanhar o jogo fechar
    /// (ROM/emulador é filho direto). Nunca serializado.
    #[serde(skip)]
    pub pid: Option<u32>,
}

pub fn launch(game: &Game) -> LaunchResult {
    let command = game.launch_command.join(" ");
    if game.id.starts_with("demo:") {
        return LaunchResult {
            ok: true,
            simulated: true,
            message: format!("Demonstração: '{}' seria aberto agora.", game.title),
            command,
            pid: None,
        };
    }
    if game.launch_command.is_empty() {
        return LaunchResult {
            ok: false,
            simulated: false,
            message: "Este jogo não tem comando de abertura.".to_string(),
            command,
            pid: None,
        };
    }
    if std::env::var("NEXOPLAY_DRY_RUN").as_deref() == Ok("1") {
        return LaunchResult {
            ok: true,
            simulated: true,
            message: format!("Modo de teste: '{}' seria aberto agora.", game.title),
            command,
            pid: None,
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
        Ok(child) => LaunchResult {
            ok: true,
            simulated: false,
            message: success.to_string(),
            command,
            pid: Some(child.id()),
        },
        Err(error) => LaunchResult {
            ok: false,
            simulated: false,
            message: format!("Não consegui executar para '{title}': {error}"),
            command,
            pid: None,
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
            pid: None,
        };
    }
    if game.installed || game.source == "roms" {
        return LaunchResult {
            ok: true,
            simulated: false,
            message: format!("'{}' já está instalado.", game.title),
            command,
            pid: None,
        };
    }
    if game.downloading {
        return LaunchResult {
            ok: true,
            simulated: false,
            message: format!("'{}' já está baixando. Sincronize para atualizar.", game.title),
            command,
            pid: None,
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
            pid: None,
        };
    }
    if std::env::var("NEXOPLAY_DRY_RUN").as_deref() == Ok("1") {
        return LaunchResult {
            ok: true,
            simulated: true,
            message: format!("Modo de teste: {}", install_message(game)),
            command,
            pid: None,
        };
    }
    spawn(&game.install_command, &install_message(game), &game.title)
}

/// Mensagem honesta de onde a desinstalação acontece.
fn uninstall_message(game: &Game) -> String {
    let joined = game.uninstall_command.join(" ");
    let freed = game
        .size_label()
        .map(|size| format!(" Libera {size}."))
        .unwrap_or_default();
    if joined.contains("steam://uninstall/") {
        format!("Desinstalando '{}' pela Steam.{freed}", game.title)
    } else if joined.contains("legendary") && joined.contains("uninstall") {
        format!("Desinstalando '{}' pelo Heroic (legendary).{freed}", game.title)
    } else if joined.contains("heroic://") {
        format!(
            "Abrindo o Heroic para desinstalar '{}': confirme por lá e depois sincronize.",
            game.title
        )
    } else if game.source == "lutris" {
        format!(
            "Abrindo o Lutris para desinstalar '{}': confirme por lá e depois sincronize.",
            game.title
        )
    } else if game.source == "hydra" {
        format!(
            "Abrindo o Hydra para apagar '{}': confirme por lá e depois sincronize.",
            game.title
        )
    } else {
        format!("Desinstalando '{}'.{freed}", game.title)
    }
}

/// Apaga/desinstala pelo `id`, somente com confirmação explícita
/// (a interface mostra a confirmação; o núcleo recusa sem ela).
/// ROM: apaga o arquivo apenas se ele estiver dentro de uma das
/// pastas de ROMs configuradas — nunca fora, nunca diretório.
pub fn uninstall(
    game: &Game,
    rom_dirs: &[std::path::PathBuf],
    confirmed: bool,
) -> LaunchResult {
    let command = game.uninstall_command.join(" ");
    if !confirmed {
        return LaunchResult {
            ok: false,
            simulated: false,
            message: format!("Confirme para apagar '{}'. Nada foi apagado.", game.title),
            command,
            pid: None,
        };
    }
    if game.id.starts_with("demo:") {
        return LaunchResult {
            ok: true,
            simulated: true,
            message: format!("Demonstração: '{}' seria apagado agora.", game.title),
            command,
            pid: None,
        };
    }
    if !game.can_uninstall() {
        return LaunchResult {
            ok: false,
            simulated: false,
            message: format!("'{}' não está instalado.", game.title),
            command,
            pid: None,
        };
    }
    if game.source == "roms" {
        return delete_rom(game, rom_dirs);
    }
    if game.uninstall_command.is_empty() {
        return LaunchResult {
            ok: false,
            simulated: false,
            message: format!(
                "Não conheço um meio de desinstalar '{}' por aqui; use o lançador da fonte.",
                game.title
            ),
            command,
            pid: None,
        };
    }
    if std::env::var("NEXOPLAY_DRY_RUN").as_deref() == Ok("1") {
        return LaunchResult {
            ok: true,
            simulated: true,
            message: format!("Modo de teste: {}", uninstall_message(game)),
            command,
            pid: None,
        };
    }
    spawn(&game.uninstall_command, &uninstall_message(game), &game.title)
}

fn delete_rom(game: &Game, rom_dirs: &[std::path::PathBuf]) -> LaunchResult {
    let fail = |message: String| LaunchResult {
        ok: false,
        simulated: false,
        message,
        command: String::new(),
        pid: None,
    };
    if game.local_path.is_empty() {
        return fail(format!("Não sei onde está o arquivo de '{}'.", game.title));
    }
    let Ok(file) = std::fs::canonicalize(&game.local_path) else {
        return fail(format!("O arquivo de '{}' não existe mais.", game.title));
    };
    if !file.is_file() {
        return fail("Só apago arquivo de ROM, nunca pasta.".to_string());
    }
    let inside = rom_dirs.iter().any(|dir| {
        std::fs::canonicalize(dir)
            .map(|root| file.starts_with(&root) && file != root)
            .unwrap_or(false)
    });
    if !inside {
        return fail(
            "Esse arquivo está fora das pastas de ROMs configuradas; não apago.".to_string(),
        );
    }
    if std::env::var("NEXOPLAY_DRY_RUN").as_deref() == Ok("1") {
        return LaunchResult {
            ok: true,
            simulated: true,
            message: format!("Modo de teste: '{}' seria apagado agora.", game.title),
            command: String::new(),
            pid: None,
        };
    }
    match std::fs::remove_file(&file) {
        Ok(()) => LaunchResult {
            ok: true,
            simulated: false,
            message: format!(
                "'{}' apagado.{}",
                game.title,
                game.size_label()
                    .map(|size| format!(" Liberou {size}."))
                    .unwrap_or_default()
            ),
            command: String::new(),
            pid: None,
        },
        Err(error) => fail(format!("Não consegui apagar '{}': {error}", game.title)),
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
    fn desinstalar_sem_confirmar_nao_apaga_nada() {
        let mut game = Game::new("steam:637650", "FFXV", "steam");
        game.installed = true;
        game.uninstall_command = vec!["xdg-open".into(), "steam://uninstall/637650".into()];
        let result = uninstall(&game, &[], false);
        assert!(!result.ok);
        assert!(result.message.contains("Confirme"), "{}", result.message);
    }

    #[test]
    fn desinstalar_steam_confirmado_simulado() {
        let mut game = Game::new("steam:637650", "FFXV", "steam");
        game.installed = true;
        game.size_bytes = Some(80 * 1024 * 1024 * 1024);
        game.uninstall_command = vec!["xdg-open".into(), "steam://uninstall/637650".into()];
        std::env::set_var("NEXOPLAY_DRY_RUN", "1");
        let result = uninstall(&game, &[], true);
        std::env::remove_var("NEXOPLAY_DRY_RUN");
        assert!(result.ok && result.simulated);
        assert!(result.message.contains("pela Steam"), "{}", result.message);
        assert!(result.message.contains("80,0 GB"), "{}", result.message);
    }

    #[test]
    fn apagar_rom_so_dentro_das_pastas_configuradas() {
        let root = std::env::temp_dir().join(format!("nexoplay-rom-del-{}", std::process::id()));
        let roms = root.join("roms/snes");
        std::fs::create_dir_all(&roms).unwrap();
        let inside = roms.join("Chrono Trigger.sfc");
        std::fs::write(&inside, b"rom").unwrap();
        let outside = root.join("fora.sfc");
        std::fs::write(&outside, b"rom").unwrap();

        let mut game = Game::new("roms:snes:Chrono Trigger.sfc", "Chrono Trigger", "roms");
        game.installed = true;
        game.local_path = outside.to_string_lossy().to_string();
        let result = uninstall(&game, &[root.join("roms")], true);
        assert!(!result.ok, "fora das pastas: recusa");
        assert!(outside.exists(), "nada apagado fora");

        game.local_path = inside.to_string_lossy().to_string();
        let result = uninstall(&game, &[root.join("roms")], false);
        assert!(!result.ok && inside.exists(), "sem confirmar: nada apagado");
        let result = uninstall(&game, &[root.join("roms")], true);
        assert!(result.ok, "{}", result.message);
        assert!(!inside.exists(), "apagou o arquivo da ROM");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn sem_comando_falha_com_mensagem() {
        let game = Game::new("steam:1", "Sem comando", "steam");
        let result = launch(&game);
        assert!(!result.ok);
    }
}
