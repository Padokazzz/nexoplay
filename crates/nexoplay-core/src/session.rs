//! Sessão de jogo lançado pelo NexoPlay: voltar ao NexoPlay
//! quando o jogo fechar, como num console.
//!
//! Duas peças: a máquina de estados pura (`SessionTracker`,
//! testável sem processo de verdade) e a detecção local de
//! "o jogo ainda está aberto?" por fonte (`is_running`).
//!
//! Como cada fonte é acompanhada:
//! - ROMs/emulador: processo filho direto lançado pelo NexoPlay.
//! - Steam: o lançamento delega à Steam (`steam -applaunch`), que
//!   sai na hora; quem fica é o processo `reaper` da Steam com
//!   `SteamLaunch AppId=<appid>` na linha de comando (Linux), ou
//!   o executável dentro de `steamapps/common/<installdir>`.
//!   Preparo de shaders também conta como "abrindo" (a casca
//!   alimenta isso a partir da atividade).
//! - Heroic/Lutris/Hydra: o lançamento delega ao lançador; o jogo
//!   é detectado pelo caminho de instalação na linha de comando
//!   do processo (Linux). Sem caminho conhecido, a detecção é
//!   `None` (desconhecido) e vale o atalho manual (Guide ou
//!   Select+Start), nunca um retorno chutado.

use crate::models::Game;

/// Quanto tempo esperar o jogo aparecer antes de desistir do
/// retorno automático (preparo de shaders conta como aparecido,
/// então isto é só para lançamento que nunca vingou).
pub const LAUNCH_GRACE_MS: u64 = 10 * 60 * 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionEvent {
    /// Nada mudou.
    None,
    /// O jogo foi visto aberto pela primeira vez.
    Started,
    /// O jogo estava aberto e fechou: voltar ao NexoPlay.
    /// Dispara uma vez só.
    Finished,
    /// Nunca apareceu dentro da graça: desistir em silêncio,
    /// sem roubar foco depois.
    Expired,
}

/// Acompanha um jogo lançado: só volta ao NexoPlay na transição
/// jogando -> fechou, uma única vez. Tempos monotônicos em ms,
/// injetados por quem chama.
#[derive(Debug, Clone)]
pub struct SessionTracker {
    pub game_id: String,
    launched_at_ms: u64,
    seen_running: bool,
    finished: bool,
    expired: bool,
}

impl SessionTracker {
    pub fn new(game_id: impl Into<String>, launched_at_ms: u64) -> Self {
        Self {
            game_id: game_id.into(),
            launched_at_ms,
            seen_running: false,
            finished: false,
            expired: false,
        }
    }

    pub fn seen_running(&self) -> bool {
        self.seen_running
    }

    pub fn is_done(&self) -> bool {
        self.finished || self.expired
    }

    /// Observa o estado atual: `Some(true)` aberto,
    /// `Some(false)` fechado, `None` desconhecido nesta fonte.
    pub fn observe(&mut self, running: Option<bool>, now_ms: u64) -> SessionEvent {
        if self.is_done() {
            return SessionEvent::None;
        }
        match running {
            Some(true) => {
                if self.seen_running {
                    SessionEvent::None
                } else {
                    self.seen_running = true;
                    SessionEvent::Started
                }
            }
            Some(false) => {
                if self.seen_running {
                    self.finished = true;
                    SessionEvent::Finished
                } else if now_ms.saturating_sub(self.launched_at_ms) >= LAUNCH_GRACE_MS {
                    self.expired = true;
                    SessionEvent::Expired
                } else {
                    // Ainda abrindo (Steam preparando, lançador
                    // subindo): espera, sem voltar antes da hora.
                    SessionEvent::None
                }
            }
            None => {
                if !self.seen_running
                    && now_ms.saturating_sub(self.launched_at_ms) >= LAUNCH_GRACE_MS
                {
                    self.expired = true;
                    SessionEvent::Expired
                } else {
                    SessionEvent::None
                }
            }
        }
    }
}

/// Como acompanhar o jogo lançado, por fonte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatchStrategy {
    /// Processo filho direto (emulador de ROM); o caminho da ROM
    /// é reserva para emulador que faz fork e o pai sai antes.
    DirectChild { rom_path: String },
    /// Steam: appid + pasta de instalação conhecida, se houver.
    SteamApp { appid: String, install_path: String },
    /// Jogo detectado pelo caminho de instalação na linha de
    /// comando do processo (Heroic/Lutris/Hydra).
    ProcessPath(String),
    /// Sem meio confiável nesta fonte/máquina: só o atalho manual.
    Unknown,
}

pub fn strategy_for(game: &Game) -> WatchStrategy {
    match game.source.as_str() {
        "roms" => WatchStrategy::DirectChild { rom_path: game.local_path.clone() },
        "steam" => WatchStrategy::SteamApp {
            appid: game.id.strip_prefix("steam:").unwrap_or("").to_string(),
            install_path: game.local_path.clone(),
        },
        "heroic" | "lutris" | "hydra" => {
            if game.local_path.trim().is_empty() {
                WatchStrategy::Unknown
            } else {
                WatchStrategy::ProcessPath(game.local_path.clone())
            }
        }
        _ => WatchStrategy::Unknown,
    }
}

/// A linha de comando é do jogo Steam deste appid? O `reaper`
/// da Steam carrega `SteamLaunch AppId=<appid>`; o executável do
/// jogo carrega o caminho de instalação. Appid casado como
/// número inteiro, sem vazar para outro jogo.
pub fn steam_cmdline_matches(cmdline: &str, appid: &str, install_path: &str) -> bool {
    if process_path_matches(cmdline, install_path) {
        return true;
    }
    if appid.is_empty() {
        return false;
    }
    for marker in ["AppId=", "AppID=", "appid="] {
        let mut rest = cmdline;
        while let Some(index) = rest.find(marker) {
            let after = &rest[index + marker.len()..];
            let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
            if digits == appid {
                return true;
            }
            rest = after;
        }
    }
    false
}

/// A linha de comando contém o caminho de instalação do jogo?
pub fn process_path_matches(cmdline: &str, install_path: &str) -> bool {
    if install_path.trim().is_empty() {
        return false;
    }
    if cmdline.contains(install_path) {
        return true;
    }
    // Wine/Proton mostra o caminho com barras invertidas
    // (Z:\\home\\...\\steamapps\\common\\Jogo): compara normalizado.
    let cmdline = cmdline.replace('\\', "/");
    let install_path = install_path.replace('\\', "/");
    cmdline.contains(&install_path)
}

/// Linhas de comando de todos os processos (Linux, via /proc).
/// `None` onde não há /proc (macOS/Windows): desconhecido, e o
/// retorno automático não chuta.
fn process_cmdlines() -> Option<Vec<String>> {
    let entries = std::fs::read_dir("/proc").ok()?;
    let own = std::process::id().to_string();
    let mut cmdlines = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name == own || !name.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        if let Ok(raw) = std::fs::read(entry.path().join("cmdline")) {
            if !raw.is_empty() {
                cmdlines.push(String::from_utf8_lossy(&raw).replace('\0', " "));
            }
        }
    }
    Some(cmdlines)
}

/// O processo filho ainda vive? Zumbi conta como fechado (o
/// emulador saiu, só falta colher). Linux via /proc; outros Unix
/// via `ps`; Windows sem meio aqui (`None`).
pub fn child_alive(pid: u32) -> Option<bool> {
    #[cfg(target_os = "linux")]
    {
        let stat = match std::fs::read_to_string(format!("/proc/{pid}/stat")) {
            Ok(stat) => stat,
            Err(_) => return Some(false),
        };
        // Campo de estado vem depois do nome entre parênteses,
        // que pode conter espaços e parênteses.
        let state = stat
            .rsplit(')')
            .next()
            .and_then(|rest| rest.trim().chars().next());
        Some(state != Some('Z') && state != Some('X'))
    }
    #[cfg(all(unix, not(target_os = "linux")))]
    {
        let output = std::process::Command::new("ps")
            .args(["-o", "stat=", "-p", &pid.to_string()])
            .output()
            .ok()?;
        let stat = String::from_utf8_lossy(&output.stdout);
        let stat = stat.trim();
        if stat.is_empty() {
            Some(false)
        } else {
            Some(!stat.starts_with('Z'))
        }
    }
    #[cfg(not(unix))]
    {
        let _ = pid;
        None
    }
}

/// O jogo acompanhado está aberto agora? `None` = não dá para
/// saber nesta fonte/máquina (não voltar por chute).
pub fn is_running(strategy: &WatchStrategy, child_pid: Option<u32>) -> Option<bool> {
    match strategy {
        WatchStrategy::DirectChild { rom_path } => {
            let child = child_pid.and_then(child_alive);
            if child == Some(true) {
                return Some(true);
            }
            match process_cmdlines() {
                Some(cmdlines) => Some(
                    cmdlines
                        .iter()
                        .any(|cmdline| process_path_matches(cmdline, rom_path)),
                ),
                None => child,
            }
        }
        WatchStrategy::SteamApp { appid, install_path } => {
            let cmdlines = process_cmdlines()?;
            Some(
                cmdlines
                    .iter()
                    .any(|cmdline| steam_cmdline_matches(cmdline, appid, install_path)),
            )
        }
        WatchStrategy::ProcessPath(path) => {
            let cmdlines = process_cmdlines()?;
            Some(
                cmdlines
                    .iter()
                    .any(|cmdline| process_path_matches(cmdline, path)),
            )
        }
        WatchStrategy::Unknown => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volta_uma_vez_so_na_transicao_jogando_fechou() {
        let mut session = SessionTracker::new("steam:637650", 0);
        // Abrindo: ainda não apareceu, não volta.
        assert_eq!(session.observe(Some(false), 1_000), SessionEvent::None);
        assert_eq!(session.observe(None, 2_000), SessionEvent::None);
        // Abriu.
        assert_eq!(session.observe(Some(true), 3_000), SessionEvent::Started);
        assert_eq!(session.observe(Some(true), 60_000), SessionEvent::None);
        // Fechou: volta uma vez só.
        assert_eq!(session.observe(Some(false), 120_000), SessionEvent::Finished);
        assert_eq!(session.observe(Some(false), 121_000), SessionEvent::None);
        assert_eq!(session.observe(Some(true), 122_000), SessionEvent::None);
        assert!(session.is_done());
    }

    #[test]
    fn nunca_apareceu_expira_sem_roubar_foco() {
        let mut session = SessionTracker::new("heroic:epic:x", 0);
        assert_eq!(session.observe(Some(false), LAUNCH_GRACE_MS - 1), SessionEvent::None);
        assert_eq!(session.observe(Some(false), LAUNCH_GRACE_MS), SessionEvent::Expired);
        assert_eq!(session.observe(Some(true), LAUNCH_GRACE_MS + 1), SessionEvent::None);
    }

    #[test]
    fn desconhecido_nao_volta_por_chute() {
        let mut session = SessionTracker::new("hydra:x", 0);
        assert_eq!(session.observe(None, 5_000), SessionEvent::None);
        // Mesmo depois de visto aberto, desconhecido não fecha.
        assert_eq!(session.observe(Some(true), 6_000), SessionEvent::Started);
        assert_eq!(session.observe(None, 999_999_999), SessionEvent::None);
        assert!(!session.is_done());
    }

    #[test]
    fn estrategia_por_fonte() {
        let rom = Game::new("roms:snes:x.sfc", "X", "roms");
        assert_eq!(
            strategy_for(&rom),
            WatchStrategy::DirectChild { rom_path: String::new() }
        );

        let mut steam = Game::new("steam:637650", "FFXV", "steam");
        steam.local_path = "/home/u/.local/share/Steam/steamapps/common/FINAL FANTASY XV".into();
        assert_eq!(
            strategy_for(&steam),
            WatchStrategy::SteamApp {
                appid: "637650".to_string(),
                install_path: steam.local_path.clone(),
            }
        );

        let mut heroic = Game::new("heroic:epic:abc", "Jogo", "heroic");
        assert_eq!(strategy_for(&heroic), WatchStrategy::Unknown);
        heroic.local_path = "/home/u/Games/Heroic/Jogo".into();
        assert_eq!(
            strategy_for(&heroic),
            WatchStrategy::ProcessPath("/home/u/Games/Heroic/Jogo".to_string())
        );
    }

    #[test]
    fn cmdline_da_steam_casa_appid_e_pasta() {
        let reaper = "/home/u/.local/share/Steam/ubuntu12_32/reaper SteamLaunch AppId=637650 -- /home/u/.local/share/Steam/steamapps/common/FINAL FANTASY XV/ffxv_s.exe";
        assert!(steam_cmdline_matches(reaper, "637650", ""));
        assert!(!steam_cmdline_matches(reaper, "63765", ""));
        assert!(!steam_cmdline_matches(reaper, "440", ""));
        let exe = "Z:\\home\\u\\.local\\share\\Steam\\steamapps\\common\\FINAL FANTASY XV\\ffxv_s.exe";
        assert!(steam_cmdline_matches(
            exe,
            "637650",
            "steamapps/common/FINAL FANTASY XV"
        ));
        assert!(!steam_cmdline_matches("steam -applaunch 637650", "637650", ""));
    }

    #[test]
    fn cmdline_por_caminho_de_instalacao() {
        assert!(process_path_matches(
            "/usr/bin/wine /home/u/Games/Heroic/Jogo/Jogo.exe",
            "/home/u/Games/Heroic/Jogo"
        ));
        assert!(!process_path_matches("/usr/bin/wine outro.exe", "/home/u/Games/Heroic/Jogo"));
        assert!(!process_path_matches("qualquer", ""));
    }

    #[test]
    fn processo_filho_morto_nao_esta_vivo() {
        // PID improvável: não existe.
        #[cfg(target_os = "linux")]
        assert_eq!(child_alive(4_000_000), Some(false));
        // O próprio processo está vivo.
        #[cfg(unix)]
        assert_eq!(child_alive(std::process::id()), Some(true));
    }
}
