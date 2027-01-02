//! Comandos Tauri de atualização do próprio app direto do GitHub.
//!
//! O núcleo (`nexoplay_core::updater`) decide versões, assets e plano
//! de instalação; aqui ficam apenas a consulta HTTP pública, download
//! com progresso real, verificação de SHA-256 e execução do instalador.

use nexoplay_core::updater::{
    self, decide_install_plan, evaluate_update, package_format_of, parse_checksum_for_asset,
    PlatformTarget, ReleaseAsset, TargetOs, UpdateDecision,
};
use serde::Serialize;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Debug, Clone, Serialize)]
pub struct UpdateStatus {
    pub state: String, // idle | checking | up_to_date | available | downloading | verifying | installing | installed | error
    pub current_version: String,
    pub latest_version: Option<String>,
    pub tag_name: Option<String>,
    pub notes_summary: Option<String>,
    pub release_url: Option<String>,
    pub has_compatible_asset: bool,
    pub percent: Option<u8>,
    pub message: String,
    pub file_path: Option<String>,
    #[serde(skip)]
    pub asset: Option<ReleaseAsset>,
    #[serde(skip)]
    pub checksum_asset: Option<ReleaseAsset>,
}

impl UpdateStatus {
    pub fn initial(current_version: &str) -> Self {
        Self {
            state: "idle".to_string(),
            current_version: current_version.to_string(),
            latest_version: None,
            tag_name: None,
            notes_summary: None,
            release_url: None,
            has_compatible_asset: false,
            percent: None,
            message: String::new(),
            file_path: None,
            asset: None,
            checksum_asset: None,
        }
    }
}

pub type SharedUpdate = Arc<Mutex<UpdateStatus>>;

fn fetch_text_url(url: &str, timeout_secs: u64) -> Result<String, String> {
    let output = Command::new("curl")
        .args([
            "-fsSL",
            "--connect-timeout",
            "8",
            "--max-time",
            &timeout_secs.to_string(),
            "-A",
            "NexoPlay-Updater",
            url,
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("Não foi possível consultar o GitHub: {e}"))?;
    if !output.status.success() {
        return Err("Não foi possível consultar as releases no GitHub agora.".to_string());
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

pub fn check_updates_sync(shared: &SharedUpdate, current_version: &str, manual: bool) -> UpdateStatus {
    {
        let mut st = shared.lock().unwrap();
        st.state = "checking".to_string();
        st.message = "Verificando atualizações…".to_string();
    }
    let target = PlatformTarget::detect();
    let json = match fetch_text_url(updater::GITHUB_RELEASES_API, 10) {
        Ok(text) => text,
        Err(err) => {
            let mut st = shared.lock().unwrap();
            if manual {
                st.state = "error".to_string();
                st.message = err;
            } else {
                // Sem rede ou GitHub fora na checagem automática: silêncio.
                st.state = "idle".to_string();
                st.message.clear();
            }
            return st.clone();
        }
    };

    let decision = evaluate_update(current_version, &json, &target);
    let mut st = shared.lock().unwrap();
    match decision {
        UpdateDecision::UpToDate { current_version } => {
            st.state = "up_to_date".to_string();
            st.current_version = current_version;
            st.latest_version = None;
            st.has_compatible_asset = false;
            st.asset = None;
            st.checksum_asset = None;
            st.percent = None;
            st.message = if manual {
                "Você já está na versão mais nova do NexoPlay.".to_string()
            } else {
                String::new()
            };
        }
        UpdateDecision::Available {
            current_version,
            latest_version,
            tag_name,
            notes_summary,
            release_url,
            asset,
            checksum_asset,
        } => {
            st.state = "available".to_string();
            st.current_version = current_version;
            st.latest_version = Some(latest_version.clone());
            st.tag_name = Some(tag_name);
            st.notes_summary = Some(notes_summary);
            st.release_url = Some(release_url);
            st.has_compatible_asset = asset.is_some();
            st.message = if asset.is_some() {
                format!("Nova versão disponível: {latest_version}")
            } else {
                format!(
                    "Versão {latest_version} disponível, mas ainda sem instalador compatível para este sistema."
                )
            };
            st.asset = asset;
            st.checksum_asset = checksum_asset;
            st.percent = None;
        }
        UpdateDecision::Error { message } => {
            if manual {
                st.state = "error".to_string();
                st.message = message;
            } else {
                st.state = "idle".to_string();
                st.message.clear();
            }
        }
    }
    st.clone()
}

fn sha256_file(path: &PathBuf) -> Result<String, String> {
    let os = TargetOs::current();
    let out = match os {
        TargetOs::Linux => Command::new("sha256sum").arg(path).output(),
        TargetOs::MacOs => Command::new("shasum").args(["-a", "256"]).arg(path).output(),
        TargetOs::Windows => Command::new("certutil")
            .arg("-hashfile")
            .arg(path)
            .arg("SHA256")
            .output(),
        TargetOs::Other => return Err("Verificação de integridade não suportada.".into()),
    }
    .map_err(|e| format!("Não foi possível verificar a integridade do arquivo: {e}"))?;

    if !out.status.success() {
        return Err("Falha ao calcular o checksum SHA-256 do arquivo.".into());
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let token = line.split_whitespace().next().unwrap_or("").trim();
        if token.len() == 64 && token.chars().all(|c| c.is_ascii_hexdigit()) {
            return Ok(token.to_lowercase());
        }
    }
    Err("Não foi possível ler o hash SHA-256 calculado.".into())
}

pub fn start_update_async(shared: SharedUpdate, confirmed: bool) -> UpdateStatus {
    if !confirmed {
        let mut st = shared.lock().unwrap();
        st.state = "error".to_string();
        st.message = "Confirmação obrigatória antes de baixar e instalar.".to_string();
        return st.clone();
    }

    let (asset, checksum_asset) = {
        let mut st = shared.lock().unwrap();
        if st.state == "downloading" || st.state == "verifying" || st.state == "installing" {
            return st.clone();
        }
        let Some(asset) = st.asset.clone() else {
            st.state = "error".to_string();
            st.message = "Esta release não tem pacote compatível com o seu sistema.".to_string();
            return st.clone();
        };
        st.state = "downloading".to_string();
        st.percent = if asset.size > 0 { Some(0) } else { None };
        st.message = format!("Baixando {}…", asset.name);
        (asset, st.checksum_asset.clone())
    };

    let shared_bg = Arc::clone(&shared);
    std::thread::spawn(move || {
        let dest = std::env::temp_dir().join(&asset.name);
        let _ = std::fs::remove_file(&dest);

        let mut child = match Command::new("curl")
            .args([
                "-fL",
                "--connect-timeout",
                "10",
                "--max-time",
                "600",
                "-A",
                "NexoPlay-Updater",
                "-o",
            ])
            .arg(&dest)
            .arg(&asset.download_url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(c) => c,
            Err(e) => {
                let mut st = shared_bg.lock().unwrap();
                st.state = "error".to_string();
                st.percent = None;
                st.message = format!("Não foi possível iniciar o download: {e}");
                return;
            }
        };

        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    if !status.success() {
                        let _ = std::fs::remove_file(&dest);
                        let mut st = shared_bg.lock().unwrap();
                        st.state = "error".to_string();
                        st.percent = None;
                        st.message = "O download da atualização falhou.".to_string();
                        return;
                    }
                    break;
                }
                Ok(None) => {
                    if asset.size > 0 {
                        if let Ok(meta) = std::fs::metadata(&dest) {
                            let pct = ((meta.len().saturating_mul(100)) / asset.size).min(99) as u8;
                            let mut st = shared_bg.lock().unwrap();
                            st.percent = Some(pct);
                        }
                    }
                    std::thread::sleep(Duration::from_millis(250));
                }
                Err(e) => {
                    let mut st = shared_bg.lock().unwrap();
                    st.state = "error".to_string();
                    st.percent = None;
                    st.message = format!("Erro durante o download: {e}");
                    return;
                }
            }
        }

        if let Some(cs_asset) = checksum_asset {
            {
                let mut st = shared_bg.lock().unwrap();
                st.state = "verifying".to_string();
                st.percent = Some(100);
                st.message = "Verificando integridade do arquivo…".to_string();
            }
            if let Ok(cs_text) = fetch_text_url(&cs_asset.download_url, 10) {
                if let Some(expected) = parse_checksum_for_asset(&cs_text, &asset.name) {
                    match sha256_file(&dest) {
                        Ok(actual) if actual == expected => {}
                        Ok(_) => {
                            let _ = std::fs::remove_file(&dest);
                            let mut st = shared_bg.lock().unwrap();
                            st.state = "error".to_string();
                            st.percent = None;
                            st.message =
                                "Integridade do arquivo não conferiu (SHA-256 diferente). Instalação recusada."
                                    .to_string();
                            return;
                        }
                        Err(err) => {
                            let _ = std::fs::remove_file(&dest);
                            let mut st = shared_bg.lock().unwrap();
                            st.state = "error".to_string();
                            st.percent = None;
                            st.message = err;
                            return;
                        }
                    }
                }
            }
        }

        let dest_str = dest.to_string_lossy().to_string();
        let format = package_format_of(&asset.name);
        let plan = decide_install_plan(&dest_str, format, TargetOs::current());
        {
            let mut st = shared_bg.lock().unwrap();
            st.state = "installing".to_string();
            st.percent = Some(100);
            st.file_path = Some(dest_str.clone());
            st.message = "Instalando atualização…".to_string();
        }

        if plan.primary_command.is_empty() {
            let mut st = shared_bg.lock().unwrap();
            st.state = "installed".to_string();
            st.message = plan.manual_hint;
            return;
        }

        let primary_ok = Command::new(&plan.primary_command[0])
            .args(&plan.primary_command[1..])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);

        if primary_ok {
            let mut st = shared_bg.lock().unwrap();
            st.state = "installed".to_string();
            st.message = if TargetOs::current() == TargetOs::Linux {
                "Atualização instalada! Você já pode reiniciar o NexoPlay.".to_string()
            } else {
                plan.manual_hint
            };
            return;
        }

        if let Some(fallback) = plan.fallback_open_command {
            let _ = Command::new(&fallback[0])
                .args(&fallback[1..])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
        }
        let mut st = shared_bg.lock().unwrap();
        st.state = "installed".to_string();
        st.message = plan.manual_hint;
    });

    shared.lock().unwrap().clone()
}

pub fn open_url(url: &str) -> Result<(), String> {
    let os = TargetOs::current();
    let res = match os {
        TargetOs::Linux => Command::new("xdg-open").arg(url).spawn(),
        TargetOs::MacOs => Command::new("open").arg(url).spawn(),
        TargetOs::Windows => Command::new("cmd").args(["/C", "start", "", url]).spawn(),
        TargetOs::Other => return Err("Não é possível abrir o navegador neste sistema.".into()),
    };
    res.map(|_| ())
        .map_err(|e| format!("Não foi possível abrir o navegador: {e}"))
}
