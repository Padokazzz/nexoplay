//! Energia e sessão do NexoPlay (no espírito do menu da Steam Big Picture).
//!
//! A interface envia somente a intenção (`"shutdown"`, `"reboot"`,
//! `"suspend"`, `"return_to_steam"`, `"exit_app"`, `"logout"`,
//! `"reboot_other_os"`) e a confirmação explícita (`confirmed: true`).
//! Nunca recebe nem monta comandos do sistema.
//!
//! A decisão de comando (`decide_command`) é pura e testável em
//! qualquer sistema operacional, separada da execução (`execute`).

use serde::Serialize;
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetOs {
    Linux,
    MacOs,
    Windows,
    Other,
}

impl TargetOs {
    pub fn current() -> Self {
        #[cfg(target_os = "linux")]
        {
            Self::Linux
        }
        #[cfg(target_os = "macos")]
        {
            Self::MacOs
        }
        #[cfg(target_os = "windows")]
        {
            Self::Windows
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
        {
            Self::Other
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerIntent {
    Shutdown,
    Reboot,
    Suspend,
    ReturnToSteam,
    ExitApp,
    Logout,
    RebootOtherOs,
}

impl PowerIntent {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "shutdown" => Some(Self::Shutdown),
            "reboot" => Some(Self::Reboot),
            "suspend" => Some(Self::Suspend),
            "return_to_steam" => Some(Self::ReturnToSteam),
            "exit_app" => Some(Self::ExitApp),
            "logout" => Some(Self::Logout),
            "reboot_other_os" => Some(Self::RebootOtherOs),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Shutdown => "shutdown",
            Self::Reboot => "reboot",
            Self::Suspend => "suspend",
            Self::ReturnToSteam => "return_to_steam",
            Self::ExitApp => "exit_app",
            Self::Logout => "logout",
            Self::RebootOtherOs => "reboot_other_os",
        }
    }

    pub fn is_destructive(self) -> bool {
        matches!(
            self,
            Self::Shutdown | Self::Reboot | Self::Logout | Self::RebootOtherOs
        )
    }
}

/// Estado do dual boot detectado em modo somente leitura.
/// Só fica disponível quando há outro sistema operacional detectado,
/// a troca é de uso único/reversível (ex.: `bootctl set-oneshot`) e
/// não exige privilégio administrativo que o app não possua.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct DualBootInfo {
    pub available: bool,
    pub target_label: String,
    #[serde(skip)]
    pub entry_id: String,
    #[serde(skip)]
    pub reversible: bool,
    #[serde(skip)]
    pub has_privilege: bool,
}

impl DualBootInfo {
    pub fn usable(&self) -> bool {
        self.available && self.reversible && self.has_privilege && !self.entry_id.is_empty()
    }
}

/// Analisa a saída de `bootctl list` (somente leitura) para detectar
/// se existe outra entrada de boot (ex.: Windows Boot Manager) em
/// sistemas systemd-boot. Só habilita se `can_oneshot_without_root`
/// for verdadeiro, garantindo que nunca exigirá privilégio ausente
/// nem alterará a ordem permanente de boot.
pub fn parse_systemd_boot_entries(
    bootctl_output: &str,
    can_oneshot_without_root: bool,
) -> DualBootInfo {
    let mut current_id = String::new();
    let mut current_title = String::new();
    let mut is_default = false;
    let mut candidate: Option<(String, String)> = None;

    let flush = |id: &str, title: &str, default: bool, out: &mut Option<(String, String)>| {
        if out.is_some() || default || id.is_empty() || title.is_empty() {
            return;
        }
        let lower = title.to_lowercase();
        if lower.contains("windows") || lower.contains("macos") || lower.contains("other") {
            *out = Some((id.to_string(), title.to_string()));
        }
    };

    for raw_line in bootctl_output.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            flush(&current_id, &current_title, is_default, &mut candidate);
            current_id.clear();
            current_title.clear();
            is_default = false;
            continue;
        }
        if let Some(rest) = line.strip_prefix("id:") {
            current_id = rest.trim().to_string();
        } else if let Some(rest) = line.strip_prefix("title:") {
            let clean = rest.trim();
            if clean.contains("(default)") {
                is_default = true;
            }
            current_title = clean.replace("(default)", "").trim().to_string();
        }
    }
    flush(&current_id, &current_title, is_default, &mut candidate);

    match candidate {
        Some((entry_id, target_label)) if can_oneshot_without_root => DualBootInfo {
            available: true,
            target_label,
            entry_id,
            reversible: true,
            has_privilege: true,
        },
        _ => DualBootInfo::default(),
    }
}

/// Detecta dual boot no sistema atual em modo estritamente somente leitura.
/// Nunca modifica NVRAM, GRUB ou ordem de boot.
pub fn detect_dual_boot(os: TargetOs) -> DualBootInfo {
    if os != TargetOs::Linux {
        return DualBootInfo::default();
    }
    // Só oferece `bootctl set-oneshot` se o usuário atual for root (uid 0),
    // pois systemd-boot exige privilégio para gravar EFI variables.
    // Sem privilégio garantido, não mostra a opção (conforme diretriz).
    let is_root = current_uid_is_root();
    if !is_root {
        return DualBootInfo::default();
    }
    let Ok(output) = Command::new("bootctl")
        .arg("list")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    else {
        return DualBootInfo::default();
    };
    if !output.status.success() {
        return DualBootInfo::default();
    }
    let text = String::from_utf8_lossy(&output.stdout);
    parse_systemd_boot_entries(&text, is_root)
}

fn current_uid_is_root() -> bool {
    #[cfg(unix)]
    {
        std::env::var("EUID").as_deref() == Ok("0")
            || std::fs::read_to_string("/proc/self/status")
                .map(|s| s.lines().any(|l| l.starts_with("Uid:\t0\t")))
                .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        false
    }
}

/// Contexto de sessão para decisão pura de comandos (ex.: `XDG_SESSION_ID`).
#[derive(Debug, Clone, Default)]
pub struct SessionEnv {
    pub xdg_session_id: Option<String>,
    pub user: Option<String>,
}

impl SessionEnv {
    pub fn from_env() -> Self {
        Self {
            xdg_session_id: std::env::var("XDG_SESSION_ID")
                .ok()
                .filter(|s| !s.trim().is_empty()),
            user: std::env::var("USER")
                .ok()
                .filter(|s| !s.trim().is_empty()),
        }
    }
}

/// Plano de execução decidido pelo núcleo de forma pura.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PowerPlan {
    /// Executa um ou mais comandos em sequência (ex.: oneshot + reboot).
    Commands {
        steps: Vec<Vec<String>>,
        success_message: String,
    },
    /// Encerra apenas o processo do NexoPlay (tratado pela casca Tauri).
    ExitApp { success_message: String },
    /// Volta à Steam Big Picture (casca libera always-on-top após abrir).
    ReturnToSteam {
        argv: Vec<String>,
        success_message: String,
    },
    /// Ação não suportada ou indisponível com segurança neste sistema.
    Unsupported(String),
}

/// Função pura: decide o comando a partir da intenção, do sistema operacional,
/// do estado de dual boot e do ambiente da sessão.
pub fn decide_command(
    intent: PowerIntent,
    os: TargetOs,
    dual_boot: &DualBootInfo,
    env: &SessionEnv,
) -> PowerPlan {
    match intent {
        PowerIntent::Shutdown => match os {
            TargetOs::Linux => PowerPlan::Commands {
                steps: vec![vec!["systemctl".into(), "poweroff".into()]],
                success_message: "Desligando o computador…".into(),
            },
            TargetOs::MacOs => PowerPlan::Commands {
                steps: vec![vec![
                    "osascript".into(),
                    "-e".into(),
                    "tell app \"System Events\" to shut down".into(),
                ]],
                success_message: "Desligando o Mac…".into(),
            },
            TargetOs::Windows => PowerPlan::Commands {
                steps: vec![vec!["shutdown".into(), "/s".into(), "/t".into(), "0".into()]],
                success_message: "Desligando o computador…".into(),
            },
            TargetOs::Other => PowerPlan::Unsupported(
                "Desligamento não é suportado neste sistema operacional.".into(),
            ),
        },
        PowerIntent::Reboot => match os {
            TargetOs::Linux => PowerPlan::Commands {
                steps: vec![vec!["systemctl".into(), "reboot".into()]],
                success_message: "Reiniciando o computador…".into(),
            },
            TargetOs::MacOs => PowerPlan::Commands {
                steps: vec![vec![
                    "osascript".into(),
                    "-e".into(),
                    "tell app \"System Events\" to restart".into(),
                ]],
                success_message: "Reiniciando o Mac…".into(),
            },
            TargetOs::Windows => PowerPlan::Commands {
                steps: vec![vec!["shutdown".into(), "/r".into(), "/t".into(), "0".into()]],
                success_message: "Reiniciando o computador…".into(),
            },
            TargetOs::Other => PowerPlan::Unsupported(
                "Reinicialização não é suportada neste sistema operacional.".into(),
            ),
        },
        PowerIntent::Suspend => match os {
            TargetOs::Linux => PowerPlan::Commands {
                steps: vec![vec!["systemctl".into(), "suspend".into()]],
                success_message: "Suspendendo o computador…".into(),
            },
            TargetOs::MacOs => PowerPlan::Commands {
                steps: vec![vec!["pmset".into(), "sleepnow".into()]],
                success_message: "Suspendendo o Mac…".into(),
            },
            TargetOs::Windows => PowerPlan::Commands {
                steps: vec![vec![
                    "rundll32.exe".into(),
                    "powrprof.dll,SetSuspendState".into(),
                    "0,1,0".into(),
                ]],
                success_message: "Suspendendo o computador…".into(),
            },
            TargetOs::Other => PowerPlan::Unsupported(
                "Suspensão não é suportada neste sistema operacional.".into(),
            ),
        },
        PowerIntent::ReturnToSteam => match os {
            TargetOs::Linux | TargetOs::MacOs | TargetOs::Windows => PowerPlan::ReturnToSteam {
                argv: vec!["steam".into(), "steam://open/bigpicture".into()],
                success_message:
                    "Voltando para a Steam Big Picture. Use Guide ou Select+Start para retornar ao NexoPlay."
                        .into(),
            },
            TargetOs::Other => PowerPlan::Unsupported(
                "Não foi possível abrir a Steam neste sistema.".into(),
            ),
        },
        PowerIntent::ExitApp => PowerPlan::ExitApp {
            success_message: "Saindo do NexoPlay…".into(),
        },
        PowerIntent::Logout => match os {
            TargetOs::Linux => {
                if let Some(session_id) = &env.xdg_session_id {
                    PowerPlan::Commands {
                        steps: vec![vec![
                            "loginctl".into(),
                            "terminate-session".into(),
                            session_id.clone(),
                        ]],
                        success_message: "Fechando a sessão do usuário…".into(),
                    }
                } else if let Some(user) = &env.user {
                    PowerPlan::Commands {
                        steps: vec![vec![
                            "loginctl".into(),
                            "terminate-user".into(),
                            user.clone(),
                        ]],
                        success_message: "Fechando a sessão do usuário…".into(),
                    }
                } else {
                    PowerPlan::Unsupported(
                        "Não foi possível identificar a sessão atual para encerrar.".into(),
                    )
                }
            }
            TargetOs::MacOs => PowerPlan::Commands {
                steps: vec![vec![
                    "osascript".into(),
                    "-e".into(),
                    "tell application \"loginwindow\" to «event aevtrlgo»".into(),
                ]],
                success_message: "Fechando a sessão do usuário…".into(),
            },
            TargetOs::Windows => PowerPlan::Commands {
                steps: vec![vec!["shutdown".into(), "/l".into()]],
                success_message: "Fechando a sessão do usuário…".into(),
            },
            TargetOs::Other => PowerPlan::Unsupported(
                "Encerramento de sessão não é suportado neste sistema.".into(),
            ),
        },
        PowerIntent::RebootOtherOs => {
            if os != TargetOs::Linux || !dual_boot.usable() {
                PowerPlan::Unsupported(
                    "Troca reversível de sistema operacional indisponível neste dispositivo."
                        .into(),
                )
            } else {
                PowerPlan::Commands {
                    steps: vec![
                        vec![
                            "bootctl".into(),
                            "set-oneshot".into(),
                            dual_boot.entry_id.clone(),
                        ],
                        vec!["systemctl".into(), "reboot".into()],
                    ],
                    success_message: format!(
                        "Reiniciando em {} (uso único, reversível)…",
                        dual_boot.target_label
                    ),
                }
            }
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PowerResult {
    pub ok: bool,
    pub simulated: bool,
    pub exit_app: bool,
    pub release_topmost: bool,
    pub message: String,
    pub command: String,
}

/// Executa uma intenção de energia/sessão já decidida, exigindo
/// `confirmed == true` (o núcleo recusa qualquer ação sem confirmação).
pub fn execute_with(
    intent_raw: &str,
    confirmed: bool,
    os: TargetOs,
    dual_boot: &DualBootInfo,
    env: &SessionEnv,
) -> PowerResult {
    let Some(intent) = PowerIntent::parse(intent_raw) else {
        return PowerResult {
            ok: false,
            simulated: false,
            exit_app: false,
            release_topmost: false,
            message: "Ação de energia desconhecida.".to_string(),
            command: String::new(),
        };
    };
    if !confirmed {
        return PowerResult {
            ok: false,
            simulated: false,
            exit_app: false,
            release_topmost: false,
            message: "Confirmação obrigatória antes de executar esta ação.".to_string(),
            command: String::new(),
        };
    }

    let plan = decide_command(intent, os, dual_boot, env);
    let dry_run = std::env::var("NEXOPLAY_DRY_RUN").as_deref() == Ok("1");

    match plan {
        PowerPlan::Unsupported(reason) => PowerResult {
            ok: false,
            simulated: false,
            exit_app: false,
            release_topmost: false,
            message: reason,
            command: String::new(),
        },
        PowerPlan::ExitApp { success_message } => PowerResult {
            ok: true,
            simulated: dry_run,
            exit_app: true,
            release_topmost: false,
            message: success_message,
            command: "exit_app".to_string(),
        },
        PowerPlan::ReturnToSteam {
            argv,
            success_message,
        } => {
            let command = argv.join(" ");
            if dry_run {
                return PowerResult {
                    ok: true,
                    simulated: true,
                    exit_app: false,
                    release_topmost: true,
                    message: format!("Modo de teste: {success_message}"),
                    command,
                };
            }
            match spawn_detached(&argv) {
                Ok(()) => PowerResult {
                    ok: true,
                    simulated: false,
                    exit_app: false,
                    release_topmost: true,
                    message: success_message,
                    command,
                },
                Err(error) => PowerResult {
                    ok: false,
                    simulated: false,
                    exit_app: false,
                    release_topmost: false,
                    message: format!("Não foi possível abrir a Steam: {error}"),
                    command,
                },
            }
        }
        PowerPlan::Commands {
            steps,
            success_message,
        } => {
            let command = steps
                .iter()
                .map(|s| s.join(" "))
                .collect::<Vec<_>>()
                .join(" && ");
            if dry_run {
                return PowerResult {
                    ok: true,
                    simulated: true,
                    exit_app: false,
                    release_topmost: false,
                    message: format!("Modo de teste: {success_message}"),
                    command,
                };
            }
            for step in &steps {
                let status = Command::new(&step[0])
                    .args(&step[1..])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::piped())
                    .output();
                match status {
                    Ok(out) if out.status.success() => {}
                    Ok(out) => {
                        let detail = String::from_utf8_lossy(&out.stderr).trim().to_string();
                        let msg = if detail.is_empty() {
                            format!(
                                "O sistema não permitiu concluir a ação (código {}).",
                                out.status.code().unwrap_or(-1)
                            )
                        } else {
                            format!("Não foi possível concluir a ação: {detail}")
                        };
                        return PowerResult {
                            ok: false,
                            simulated: false,
                            exit_app: false,
                            release_topmost: false,
                            message: msg,
                            command,
                        };
                    }
                    Err(error) => {
                        return PowerResult {
                            ok: false,
                            simulated: false,
                            exit_app: false,
                            release_topmost: false,
                            message: format!("Não foi possível executar '{}': {error}", step[0]),
                            command,
                        };
                    }
                }
            }
            PowerResult {
                ok: true,
                simulated: false,
                exit_app: false,
                release_topmost: false,
                message: success_message,
                command,
            }
        }
    }
}

fn spawn_detached(argv: &[String]) -> std::io::Result<()> {
    let mut cmd = Command::new(&argv[0]);
    cmd.args(&argv[1..])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    cmd.spawn().map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recusa_intencao_sem_confirmacao_ou_desconhecida() {
        let env = SessionEnv::default();
        let db = DualBootInfo::default();
        let r1 = execute_with("shutdown", false, TargetOs::Linux, &db, &env);
        assert!(!r1.ok);
        assert!(r1.message.contains("Confirmação"));

        let r2 = execute_with("rm -rf /", true, TargetOs::Linux, &db, &env);
        assert!(!r2.ok);
        assert!(r2.message.contains("desconhecida"));
    }

    #[test]
    fn decide_comandos_por_sistema_operacional() {
        let env = SessionEnv {
            xdg_session_id: Some("42".into()),
            user: Some("leonardo".into()),
        };
        let db = DualBootInfo::default();

        assert_eq!(
            decide_command(PowerIntent::Shutdown, TargetOs::Linux, &db, &env),
            PowerPlan::Commands {
                steps: vec![vec!["systemctl".into(), "poweroff".into()]],
                success_message: "Desligando o computador…".into(),
            }
        );
        assert_eq!(
            decide_command(PowerIntent::Reboot, TargetOs::Windows, &db, &env),
            PowerPlan::Commands {
                steps: vec![vec!["shutdown".into(), "/r".into(), "/t".into(), "0".into()]],
                success_message: "Reiniciando o computador…".into(),
            }
        );
        assert_eq!(
            decide_command(PowerIntent::Suspend, TargetOs::MacOs, &db, &env),
            PowerPlan::Commands {
                steps: vec![vec!["pmset".into(), "sleepnow".into()]],
                success_message: "Suspendendo o Mac…".into(),
            }
        );
        assert_eq!(
            decide_command(PowerIntent::Logout, TargetOs::Linux, &db, &env),
            PowerPlan::Commands {
                steps: vec![vec![
                    "loginctl".into(),
                    "terminate-session".into(),
                    "42".into()
                ]],
                success_message: "Fechando a sessão do usuário…".into(),
            }
        );
    }

    #[test]
    fn dual_boot_so_habilita_quando_reversivel_e_com_privilegio() {
        let sample = "\
type: type1
title: Nobara Linux (default)
id: nobara.conf

type: type2
title: Windows Boot Manager
id: auto-windows
";
        let sem_privilegio = parse_systemd_boot_entries(sample, false);
        assert!(!sem_privilegio.usable());
        assert!(!sem_privilegio.available);

        let com_privilegio = parse_systemd_boot_entries(sample, true);
        assert!(com_privilegio.usable());
        assert_eq!(com_privilegio.target_label, "Windows Boot Manager");

        let env = SessionEnv::default();
        assert!(matches!(
            decide_command(PowerIntent::RebootOtherOs, TargetOs::Linux, &sem_privilegio, &env),
            PowerPlan::Unsupported(_)
        ));
        assert_eq!(
            decide_command(PowerIntent::RebootOtherOs, TargetOs::Linux, &com_privilegio, &env),
            PowerPlan::Commands {
                steps: vec![
                    vec!["bootctl".into(), "set-oneshot".into(), "auto-windows".into()],
                    vec!["systemctl".into(), "reboot".into()],
                ],
                success_message: "Reiniciando em Windows Boot Manager (uso único, reversível)…".into(),
            }
        );
    }

    #[test]
    fn sair_e_voltar_para_steam_sao_decididos_sem_tocar_no_sistema() {
        let env = SessionEnv::default();
        let db = DualBootInfo::default();
        assert!(matches!(
            decide_command(PowerIntent::ExitApp, TargetOs::Linux, &db, &env),
            PowerPlan::ExitApp { .. }
        ));
        assert_eq!(
            decide_command(PowerIntent::ReturnToSteam, TargetOs::Linux, &db, &env),
            PowerPlan::ReturnToSteam {
                argv: vec!["steam".into(), "steam://open/bigpicture".into()],
                success_message:
                    "Voltando para a Steam Big Picture. Use Guide ou Select+Start para retornar ao NexoPlay."
                        .into(),
            }
        );
    }
}
