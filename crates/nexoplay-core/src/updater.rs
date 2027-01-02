//! Atualização do NexoPlay direto das releases públicas do GitHub.
//!
//! O núcleo decide de forma pura e testável:
//! - interpretação e comparação de versões (incluindo sufixo `-teste`),
//! - escolha do asset compatível com o sistema e formato de pacote,
//! - extração de checksum SHA-256 quando a release fornecer,
//! - montagem do plano de instalação por sistema operacional.
//!
//! Nenhuma chamada de rede ou instalação real acontece nos testes.

use serde::{Deserialize, Serialize};
use std::path::Path;

pub const GITHUB_RELEASES_API: &str =
    "https://api.github.com/repos/Padokazzz/nexoplay/releases?per_page=10";
pub const GITHUB_RELEASES_PAGE: &str = "https://github.com/Padokazzz/nexoplay/releases";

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum PackageFormat {
    Rpm,
    Deb,
    MacInstaller,
    WindowsInstaller,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformTarget {
    pub os: TargetOs,
    pub arch: String,
    pub linux_pkg: Option<PackageFormat>,
}

impl PlatformTarget {
    pub fn detect() -> Self {
        let os = TargetOs::current();
        let arch = std::env::consts::ARCH.to_string();
        let linux_pkg = if os == TargetOs::Linux {
            detect_linux_package_format()
        } else {
            None
        };
        Self {
            os,
            arch,
            linux_pkg,
        }
    }
}

/// Detecta se a distro Linux atual usa RPM (Fedora/Nobara/RHEL) ou DEB (Debian/Ubuntu).
fn detect_linux_package_format() -> Option<PackageFormat> {
    if Path::new("/usr/bin/rpm").exists() || Path::new("/bin/rpm").exists() {
        // Sistemas baseados em Debian raramente têm rpm instalado;
        // se tiverem dpkg e apt-get, preferimos DEB.
        if Path::new("/usr/bin/dpkg").exists() && Path::new("/etc/debian_version").exists() {
            return Some(PackageFormat::Deb);
        }
        return Some(PackageFormat::Rpm);
    }
    if Path::new("/usr/bin/dpkg").exists() || Path::new("/bin/dpkg").exists() {
        return Some(PackageFormat::Deb);
    }
    None
}

/// Versão semântica simples com suporte a sufixo de pré-release (ex.: `v0.3.8-teste`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemVer {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub prerelease: Option<String>,
}

impl SemVer {
    pub fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw.trim().trim_start_matches(['v', 'V']);
        if trimmed.is_empty() {
            return None;
        }
        let (core, pre) = match trimmed.split_once('-') {
            Some((c, p)) => (c, Some(p.trim().to_string()).filter(|s| !s.is_empty())),
            None => (trimmed, None),
        };
        let mut parts = core.split('.');
        let major = parts.next()?.parse::<u64>().ok()?;
        let minor = parts.next()?.parse::<u64>().ok()?;
        let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            major,
            minor,
            patch,
            prerelease: pre,
        })
    }

    pub fn normalized(&self) -> String {
        match &self.prerelease {
            Some(pre) => format!("{}.{}.{}-{pre}", self.major, self.minor, self.patch),
            None => format!("{}.{}.{}", self.major, self.minor, self.patch),
        }
    }
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (&self.prerelease, &other.prerelease) {
                (None, None) => std::cmp::Ordering::Equal,
                // Versão estável é sempre mais nova que pré-release da mesma base.
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (Some(_), None) => std::cmp::Ordering::Less,
                (Some(a), Some(b)) => a.cmp(b),
            })
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseAsset {
    pub name: String,
    #[serde(rename = "browser_download_url")]
    pub download_url: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub content_type: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct GithubRelease {
    pub tag_name: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub html_url: String,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub assets: Vec<ReleaseAsset>,
}

pub fn parse_releases_json(json: &str) -> Result<Vec<GithubRelease>, String> {
    let releases: Vec<GithubRelease> = serde_json::from_str(json)
        .map_err(|_| "Resposta inválida da API de releases do GitHub.".to_string())?;
    Ok(releases.into_iter().filter(|r| !r.draft).collect())
}

pub fn pick_latest_release(releases: &[GithubRelease]) -> Option<(&GithubRelease, SemVer)> {
    releases
        .iter()
        .filter_map(|r| SemVer::parse(&r.tag_name).map(|v| (r, v)))
        .max_by(|a, b| a.1.cmp(&b.1))
}

fn arch_matches(asset_name_lower: &str, arch: &str) -> bool {
    let is_arm = arch == "aarch64" || arch == "arm64";
    if is_arm {
        asset_name_lower.contains("aarch64") || asset_name_lower.contains("arm64")
    } else {
        asset_name_lower.contains("x86_64")
            || asset_name_lower.contains("amd64")
            || asset_name_lower.contains("x64")
            || (!asset_name_lower.contains("aarch64") && !asset_name_lower.contains("arm64"))
    }
}

pub fn package_format_of(asset_name: &str) -> PackageFormat {
    let lower = asset_name.to_lowercase();
    if lower.ends_with(".rpm") {
        PackageFormat::Rpm
    } else if lower.ends_with(".deb") {
        PackageFormat::Deb
    } else if lower.ends_with(".dmg") || lower.ends_with(".pkg") {
        PackageFormat::MacInstaller
    } else if lower.ends_with(".exe") || lower.ends_with(".msi") {
        PackageFormat::WindowsInstaller
    } else {
        PackageFormat::Unknown
    }
}

pub fn select_asset_for_target<'a>(
    release: &'a GithubRelease,
    target: &PlatformTarget,
) -> Option<&'a ReleaseAsset> {
    let expected = match target.os {
        TargetOs::Linux => target.linux_pkg?,
        TargetOs::MacOs => PackageFormat::MacInstaller,
        TargetOs::Windows => PackageFormat::WindowsInstaller,
        TargetOs::Other => return None,
    };
    let mut candidates: Vec<&ReleaseAsset> = release
        .assets
        .iter()
        .filter(|a| package_format_of(&a.name) == expected)
        .filter(|a| !a.name.to_lowercase().ends_with(".sig"))
        .collect();
    if candidates.is_empty() {
        return None;
    }
    candidates.sort_by_key(|a| {
        let lower = a.name.to_lowercase();
        let arch_score = if arch_matches(&lower, &target.arch) { 0 } else { 1 };
        let exe_score = if expected == PackageFormat::WindowsInstaller && lower.ends_with(".msi") {
            0
        } else {
            1
        };
        (arch_score, exe_score)
    });
    candidates
        .into_iter()
        .find(|a| arch_matches(&a.name.to_lowercase(), &target.arch))
}

pub fn find_checksum_asset<'a>(
    release: &'a GithubRelease,
    asset_name: &str,
) -> Option<&'a ReleaseAsset> {
    let specific = format!("{asset_name}.sha256").to_lowercase();
    release.assets.iter().find(|a| {
        let lower = a.name.to_lowercase();
        lower == specific
            || lower == "sha256sums"
            || lower == "sha256sums.txt"
            || lower == "checksums.txt"
    })
}

pub fn parse_checksum_for_asset(text: &str, asset_name: &str) -> Option<String> {
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.is_empty() {
            continue;
        }
        let hash = parts[0].trim();
        if hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        if parts.len() == 1 {
            return Some(hash.to_lowercase());
        }
        let file = parts[1].trim_start_matches('*');
        if file == asset_name || file.ends_with(&format!("/{asset_name}")) {
            return Some(hash.to_lowercase());
        }
    }
    None
}

pub fn summarize_notes(body: &str) -> String {
    let lines: Vec<&str> = body
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .take(6)
        .collect();
    let summary = lines.join("\n");
    if summary.chars().count() > 420 {
        let clipped: String = summary.chars().take(417).collect();
        format!("{clipped}…")
    } else if summary.is_empty() {
        "Sem notas nesta release.".to_string()
    } else {
        summary
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status")]
pub enum UpdateDecision {
    #[serde(rename = "up_to_date")]
    UpToDate { current_version: String },
    #[serde(rename = "available")]
    Available {
        current_version: String,
        latest_version: String,
        tag_name: String,
        notes_summary: String,
        release_url: String,
        asset: Option<ReleaseAsset>,
        checksum_asset: Option<ReleaseAsset>,
    },
    #[serde(rename = "error")]
    Error { message: String },
}

pub fn evaluate_update(
    current_version: &str,
    releases_json: &str,
    target: &PlatformTarget,
) -> UpdateDecision {
    let Some(current) = SemVer::parse(current_version) else {
        return UpdateDecision::Error {
            message: "Versão atual do aplicativo inválida.".into(),
        };
    };
    let releases = match parse_releases_json(releases_json) {
        Ok(list) => list,
        Err(message) => return UpdateDecision::Error { message },
    };
    let Some((latest_release, latest_ver)) = pick_latest_release(&releases) else {
        return UpdateDecision::UpToDate {
            current_version: current.normalized(),
        };
    };
    if latest_ver <= current {
        return UpdateDecision::UpToDate {
            current_version: current.normalized(),
        };
    }
    let asset = select_asset_for_target(latest_release, target).cloned();
    let checksum_asset = asset
        .as_ref()
        .and_then(|a| find_checksum_asset(latest_release, &a.name))
        .cloned();
    let release_url = if latest_release.html_url.is_empty() {
        GITHUB_RELEASES_PAGE.to_string()
    } else {
        latest_release.html_url.clone()
    };

    UpdateDecision::Available {
        current_version: current.normalized(),
        latest_version: latest_ver.normalized(),
        tag_name: latest_release.tag_name.clone(),
        notes_summary: summarize_notes(&latest_release.body),
        release_url,
        asset,
        checksum_asset,
    }
}

/// Plano de instalação decidido pelo núcleo para o pacote já baixado e validado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallPlan {
    pub primary_command: Vec<String>,
    pub fallback_open_command: Option<Vec<String>>,
    pub manual_hint: String,
}

pub fn decide_install_plan(file_path: &str, format: PackageFormat, os: TargetOs) -> InstallPlan {
    match (os, format) {
        (TargetOs::Linux, PackageFormat::Rpm) => InstallPlan {
            primary_command: vec![
                "pkexec".into(),
                "dnf".into(),
                "install".into(),
                "-y".into(),
                file_path.into(),
            ],
            fallback_open_command: Some(vec!["xdg-open".into(), file_path.into()]),
            manual_hint: format!(
                "Pacote salvo em {file_path}. Instale pelo gerenciador de pacotes do sistema."
            ),
        },
        (TargetOs::Linux, PackageFormat::Deb) => InstallPlan {
            primary_command: vec![
                "pkexec".into(),
                "apt-get".into(),
                "install".into(),
                "-y".into(),
                file_path.into(),
            ],
            fallback_open_command: Some(vec!["xdg-open".into(), file_path.into()]),
            manual_hint: format!(
                "Pacote salvo em {file_path}. Instale pelo gerenciador de pacotes do sistema."
            ),
        },
        (TargetOs::MacOs, PackageFormat::MacInstaller) => InstallPlan {
            primary_command: vec!["open".into(), file_path.into()],
            fallback_open_command: None,
            manual_hint: format!(
                "Instalador aberto ({file_path}). Conclua a instalação na janela do macOS."
            ),
        },
        (TargetOs::Windows, PackageFormat::WindowsInstaller) => InstallPlan {
            primary_command: vec![
                "cmd".into(),
                "/C".into(),
                "start".into(),
                "".into(),
                file_path.into(),
            ],
            fallback_open_command: None,
            manual_hint: format!(
                "Instalador aberto ({file_path}). Siga as etapas na tela para concluir."
            ),
        },
        _ => InstallPlan {
            primary_command: Vec::new(),
            fallback_open_command: None,
            manual_hint: format!("Arquivo salvo em {file_path}."),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_releases_json() -> &'static str {
        r#"[
          {
            "tag_name": "v0.3.9-teste",
            "name": "NexoPlay 0.3.9 Teste",
            "body": "- Menu de energia\n- Melhorias no controle",
            "html_url": "https://github.com/Padokazzz/nexoplay/releases/tag/v0.3.9-teste",
            "draft": false,
            "prerelease": true,
            "assets": [
              { "name": "nexoplay_0.3.9_amd64.deb", "browser_download_url": "https://example.com/nexoplay.deb", "size": 1000 },
              { "name": "nexoplay-0.3.9-1.x86_64.rpm", "browser_download_url": "https://example.com/nexoplay.rpm", "size": 1100 },
              { "name": "NexoPlay_0.3.9_aarch64.dmg", "browser_download_url": "https://example.com/nexoplay.dmg", "size": 1200 },
              { "name": "NexoPlay_0.3.9_x64-setup.exe", "browser_download_url": "https://example.com/nexoplay.exe", "size": 1300 },
              { "name": "SHA256SUMS", "browser_download_url": "https://example.com/SHA256SUMS", "size": 200 }
            ]
          },
          {
            "tag_name": "v0.3.8-teste",
            "name": "NexoPlay 0.3.8 Teste",
            "body": "Anterior",
            "html_url": "https://github.com/Padokazzz/nexoplay/releases/tag/v0.3.8-teste",
            "draft": false,
            "prerelease": true,
            "assets": []
          }
        ]"#
    }

    #[test]
    fn compara_versoes_com_e_sem_sufixo_teste() {
        let v38t = SemVer::parse("v0.3.8-teste").unwrap();
        let v38 = SemVer::parse("0.3.8").unwrap();
        let v39t = SemVer::parse("v0.3.9-teste").unwrap();
        assert!(v39t > v38);
        assert!(v38 > v38t);
        assert!(v39t > v38t);
    }

    #[test]
    fn escolhe_asset_correto_por_sistema_e_checksum() {
        let linux_rpm = PlatformTarget {
            os: TargetOs::Linux,
            arch: "x86_64".into(),
            linux_pkg: Some(PackageFormat::Rpm),
        };
        match evaluate_update("0.3.8", fake_releases_json(), &linux_rpm) {
            UpdateDecision::Available {
                latest_version,
                asset,
                checksum_asset,
                ..
            } => {
                assert_eq!(latest_version, "0.3.9-teste");
                assert_eq!(asset.unwrap().name, "nexoplay-0.3.9-1.x86_64.rpm");
                assert_eq!(checksum_asset.unwrap().name, "SHA256SUMS");
            }
            other => panic!("esperava Available, veio {other:?}"),
        }

        let mac = PlatformTarget {
            os: TargetOs::MacOs,
            arch: "aarch64".into(),
            linux_pkg: None,
        };
        match evaluate_update("0.3.8", fake_releases_json(), &mac) {
            UpdateDecision::Available { asset, .. } => {
                assert_eq!(asset.unwrap().name, "NexoPlay_0.3.9_aarch64.dmg");
            }
            other => panic!("esperava Available no macOS, veio {other:?}"),
        }

        let win = PlatformTarget {
            os: TargetOs::Windows,
            arch: "x86_64".into(),
            linux_pkg: None,
        };
        match evaluate_update("0.3.8", fake_releases_json(), &win) {
            UpdateDecision::Available { asset, .. } => {
                assert_eq!(asset.unwrap().name, "NexoPlay_0.3.9_x64-setup.exe");
            }
            other => panic!("esperava Available no Windows, veio {other:?}"),
        }
    }

    #[test]
    fn ja_atualizado_e_release_sem_asset_compativel() {
        let linux_deb = PlatformTarget {
            os: TargetOs::Linux,
            arch: "x86_64".into(),
            linux_pkg: Some(PackageFormat::Deb),
        };
        assert!(matches!(
            evaluate_update("0.3.9-teste", fake_releases_json(), &linux_deb),
            UpdateDecision::UpToDate { .. }
        ));

        let no_asset_json = r#"[{"tag_name": "v0.4.0-teste", "assets": []}]"#;
        match evaluate_update("0.3.8", no_asset_json, &linux_deb) {
            UpdateDecision::Available {
                asset,
                release_url,
                ..
            } => {
                assert!(asset.is_none());
                assert_eq!(release_url, GITHUB_RELEASES_PAGE);
            }
            other => panic!("esperava Available sem asset, veio {other:?}"),
        }
    }

    #[test]
    fn interpreta_checksum_sha256() {
        let hash = "a".repeat(64);
        let text = format!("{hash}  nexoplay-0.3.9-1.x86_64.rpm\n");
        assert_eq!(
            parse_checksum_for_asset(&text, "nexoplay-0.3.9-1.x86_64.rpm").as_deref(),
            Some(hash.as_str())
        );
        assert_eq!(parse_checksum_for_asset(&text, "outro.rpm"), None);
    }
}
