//! Fonte Steam.
//!
//! Jogos instalados são lidos dos arquivos locais
//! (`libraryfolders.vdf` + `appmanifest_*.acf`), sem rede e sem
//! login, em Linux, macOS e Windows. A biblioteca completa
//! (incluindo não instalados) é opcional: com SteamID e chave da
//! API Web nas Contas, a resposta de `IPlayerService/GetOwnedGames`
//! é interpretada por [`parse_owned_games`] para navegar por tudo
//! sem instalar nada. A abertura é sempre delegada à Steam
//! (`steam -applaunch`), que cuida de Proton, overlay e controle.

use crate::config::Config;
use crate::models::{sort_by_title, Activity, Game};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Extrai pares chave/valor simples de arquivos VDF/ACF
/// (`"chave"  "valor"`), com chaves em minúsculas.
pub fn parse_keyvalues(text: &str) -> BTreeMap<String, String> {
    let mut pairs = BTreeMap::new();
    for line in text.lines() {
        let mut quoted = line.split('"').skip(1).step_by(2);
        if let (Some(key), Some(value)) = (quoted.next(), quoted.next()) {
            if !key.is_empty() {
                pairs.insert(key.to_lowercase(), value.to_string());
            }
        }
    }
    pairs
}

/// Raízes de biblioteca: a principal mais as do `libraryfolders.vdf`
/// (formato atual com `path` e antigo com chaves numéricas).
pub fn library_roots(steam_root: &Path) -> Vec<PathBuf> {
    let mut roots = vec![steam_root.to_path_buf()];
    let vdf = steam_root.join("steamapps").join("libraryfolders.vdf");
    let Ok(text) = std::fs::read_to_string(&vdf) else {
        return roots;
    };
    for (key, value) in parse_keyvalues(&text) {
        let is_path = key == "path";
        let is_old_numeric = key.chars().all(|c| c.is_ascii_digit())
            && (value.starts_with('/') || value.contains(":\\"));
        if is_path || is_old_numeric {
            let candidate = PathBuf::from(&value);
            if !roots.contains(&candidate) {
                roots.push(candidate);
            }
        }
    }
    roots
}

/// AppIDs conhecidos de ferramentas da Steam (Proton em todas as
/// variantes, runtimes e redistribuíveis). Elas são instaladas como
/// se fossem jogos, mas não são jogos: ficam fora da biblioteca,
/// salvo se o usuário selecionar mostrar ferramentas nos ajustes.
const STEAM_TOOL_APPIDS: [&str; 18] = [
    "228980",  // Steamworks Common Redistributables
    "858280",  // Proton 3.7
    "930400",  // Proton 3.16
    "1054830", // Proton 4.2
    "1113280", // Proton 4.11
    "1245040", // Proton 5.0
    "1420170", // Proton 5.13
    "1493710", // Proton Experimental
    "1580130", // Proton 6.3
    "1887720", // Proton 7.0
    "2180100", // Proton Hotfix
    "2348590", // Proton 8.0
    "2805730", // Proton 9.0
    "1070560", // Steam Linux Runtime 1.0 (scout)
    "1391110", // Steam Linux Runtime 2.0 (soldier)
    "1628350", // Steam Linux Runtime 3.0 (sniper)
    "1161040", // Proton BattlEye Runtime
    "1826330", // Proton EasyAntiCheat Runtime
];

/// É uma ferramenta da Steam (Proton, runtime, Steamworks...),
/// pelo appid conhecido ou pelo título? O título cobre variantes
/// futuras (ex.: "Proton 10.0") sem precisar atualizar a lista.
pub fn is_steam_tool(appid: &str, title: &str) -> bool {
    if STEAM_TOOL_APPIDS.contains(&appid) {
        return true;
    }
    let title = title.trim().to_lowercase();
    title == "proton"
        || title.starts_with("proton ")
        || title.starts_with("proton-")
        || title.contains("steam linux runtime")
        || title.contains("steam runtime")
        || title.contains("steamworks")
}

/// Remove as ferramentas da lista, salvo se `show_tools` estiver
/// selecionado nos ajustes.
pub fn retain_visible(games: &mut Vec<Game>, show_tools: bool) {
    if show_tools {
        return;
    }
    games.retain(|game| {
        let appid = game.id.strip_prefix("steam:").unwrap_or("");
        !is_steam_tool(appid, &game.title)
    });
}

fn cover_url(appid: &str) -> String {
    format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{appid}/library_600x900.jpg")
}

fn steam_game(appid: &str, title: &str, installed: bool) -> Game {
    let mut game = Game::new(format!("steam:{appid}"), title, "steam");
    game.installed = installed;
    game.cover = cover_url(appid);
    game.launch_command = vec![
        "steam".to_string(),
        "-applaunch".to_string(),
        appid.to_string(),
    ];
    // Baixar é pela própria Steam: o protocolo abre a instalação
    // nela, que cuida de fila, Proton e runtimes.
    game.install_command =
        super::heroic::open_url_command(&format!("steam://install/{appid}"));
    game.uninstall_command =
        super::heroic::open_url_command(&format!("steam://uninstall/{appid}"));
    game.platform = "Steam".to_string();
    game
}

/// Percentual de download do manifesto: bytes baixados sobre o
/// total; com o download completo, usa a etapa de gravação
/// (staging). Sem números utilizáveis, `None` (não inventa).
pub fn download_percent(data: &BTreeMap<String, String>) -> Option<u8> {
    let number = |key: &str| data.get(key).and_then(|v| v.parse::<u64>().ok());
    let percent = |done: u64, total: u64| -> Option<u8> {
        if total == 0 {
            return None;
        }
        Some(((done.min(total) * 100) / total) as u8)
    };
    if let (Some(done), Some(total)) = (number("bytesdownloaded"), number("bytestodownload")) {
        if done < total {
            return percent(done, total);
        }
    }
    if let (Some(done), Some(total)) = (number("bytesstaged"), number("bytestostage")) {
        if let Some(p) = percent(done, total) {
            return Some(p);
        }
    }
    match (number("bytesdownloaded"), number("bytestodownload")) {
        (Some(done), Some(total)) => percent(done, total),
        _ => None,
    }
}

/// O appid aparece como número inteiro na linha (não como pedaço
/// de outro número maior, ex.: manifestos e timestamps)?
fn line_mentions_appid(line: &str, appid: &str) -> bool {
    line.match_indices(appid).any(|(start, _)| {
        let before_ok = start == 0
            || !line.as_bytes()[start - 1].is_ascii_digit();
        let end = start + appid.len();
        let after_ok = end >= line.len() || !line.as_bytes()[end].is_ascii_digit();
        before_ok && after_ok
    })
}

/// Preparo de shaders a partir do `shader_log.txt`: a última linha
/// relevante do appid manda. "Still replaying <appid> (49%, ...)"
/// é progresso; conclusão posterior encerra o estado (`None`).
pub fn parse_shader_log(text: &str, appid: &str) -> Option<Activity> {
    let mut activity = None;
    for line in text.lines() {
        if !line_mentions_appid(line, appid) {
            continue;
        }
        let lower = line.to_lowercase();
        if lower.contains("still replaying") {
            let percent = line
                .split('(')
                .nth(1)
                .and_then(|rest| rest.split('%').next())
                .and_then(|n| n.trim().parse::<u8>().ok())
                .map(|p| p.min(100));
            activity = Some(Activity::new("preparing_shaders", percent));
        } else if lower.contains("starting processing job")
            || lower.contains("starting replay")
        {
            activity = Some(Activity::new("preparing_shaders", None));
        } else if lower.contains("finished")
            || lower.contains("replay complete")
            || lower.contains("done replaying")
            || lower.contains("processing complete")
        {
            activity = None;
        }
    }
    activity
}

/// Erro claro a partir do `content_log.txt`: falta de espaço vira
/// aviso compreensível; outros erros não são chutados.
pub fn parse_content_log(text: &str, appid: &str) -> Option<Activity> {
    let mut activity = None;
    for line in text.lines() {
        if !line_mentions_appid(line, appid) {
            continue;
        }
        let lower = line.to_lowercase();
        if lower.contains("not enough disk quota")
            || lower.contains("not enough disk space")
            || lower.contains("disk quota")
        {
            activity = Some(Activity::error(
                "Sem espaço no disco para baixar. Libere espaço e tente de novo.",
            ));
        } else if lower.contains("state changed") && lower.contains("fully installed") {
            activity = None;
        }
    }
    activity
}

/// Lê só o fim de um log (eles crescem muito) e só se ele foi
/// mexido há pouco: atividade velha não pode assombrar a tela.
fn recent_log_tail(path: &Path, max_age_secs: u64) -> Option<String> {
    let metadata = std::fs::metadata(path).ok()?;
    let modified = metadata.modified().ok()?;
    if modified.elapsed().map(|d| d.as_secs()).unwrap_or(u64::MAX) > max_age_secs {
        return None;
    }
    let text = std::fs::read_to_string(path).ok()?;
    let tail_start = text.len().saturating_sub(256 * 1024);
    Some(text[tail_start..].to_string())
}

/// Atividades vindas dos logs da Steam, por appid.
fn log_activities(steam_root: &Path) -> BTreeMap<String, Activity> {
    let logs = steam_root.join("logs");
    let shader = recent_log_tail(&logs.join("shader_log.txt"), 15 * 60);
    let content = recent_log_tail(&logs.join("content_log.txt"), 60 * 60);
    let mut activities = BTreeMap::new();
    // Os appids são descobertos das próprias linhas relevantes.
    let mut appids: Vec<String> = Vec::new();
    for text in [&shader, &content].into_iter().flatten() {
        for line in text.lines() {
            for token in line.split(|c: char| !c.is_ascii_digit()) {
                if token.len() >= 3 && token.len() <= 10 && !appids.contains(&token.to_string()) {
                    appids.push(token.to_string());
                }
            }
        }
    }
    for appid in appids {
        if let Some(activity) = shader
            .as_deref()
            .and_then(|text| parse_shader_log(text, &appid))
        {
            activities.insert(appid, activity);
        } else if let Some(activity) = content
            .as_deref()
            .and_then(|text| parse_content_log(text, &appid))
        {
            activities.insert(appid, activity);
        }
    }
    activities
}

/// Jogos instalados, por appid, lidos dos manifestos locais.
pub fn installed_games(steam_root: &Path) -> BTreeMap<String, Game> {
    let mut games = BTreeMap::new();
    for root in library_roots(steam_root) {
        let apps = root.join("steamapps");
        let Ok(read_dir) = std::fs::read_dir(&apps) else {
            continue;
        };
        let mut manifests: Vec<PathBuf> = read_dir
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.file_name()
                    .map(|name| {
                        let name = name.to_string_lossy();
                        name.starts_with("appmanifest_") && name.ends_with(".acf")
                    })
                    .unwrap_or(false)
            })
            .collect();
        manifests.sort();
        for manifest in manifests {
            let Ok(text) = std::fs::read_to_string(&manifest) else {
                continue;
            };
            let data = parse_keyvalues(&text);
            let (Some(appid), Some(name)) = (data.get("appid"), data.get("name")) else {
                continue;
            };
            if appid.is_empty() || name.is_empty() {
                continue;
            }
            let flags: u64 = data
                .get("stateflags")
                .and_then(|v| v.parse().ok())
                .unwrap_or(4);
            // StateFlags: 4 = totalmente instalado; bits de
            // download/atualização em andamento abaixo.
            let downloading = flags & (256 | 1024 | 262144 | 524288 | 1048576 | 2097152 | 4194304) != 0;
            let mut game = steam_game(appid, name, flags & 4 != 0 && !downloading);
            game.size_bytes = data.get("sizeondisk").and_then(|v| v.parse().ok());
            // Pasta de instalação: acompanhar o jogo aberto e
            // voltar ao NexoPlay quando ele fechar.
            if let Some(installdir) = data.get("installdir").filter(|d| !d.is_empty()) {
                game.local_path = apps
                    .join("common")
                    .join(installdir)
                    .to_string_lossy()
                    .to_string();
            }
            if downloading {
                game.set_activity(Activity::new(
                    "downloading",
                    download_percent(&data),
                ));
            }
            games.insert(appid.clone(), game);
        }
    }
    // Logs recentes: preparo de shaders e erros claros por cima
    // do estado do manifesto (baixando continua mandando).
    for (appid, activity) in log_activities(steam_root) {
        if let Some(game) = games.get_mut(&appid) {
            if game.activity.state != "downloading" {
                game.set_activity(activity);
            }
        }
    }
    games
}

/// Interpreta a resposta de `GetOwnedGames` (biblioteca completa).
/// A chamada de rede fica na casca do app; aqui só o parse, testável.
pub fn parse_owned_games(payload: &serde_json::Value) -> BTreeMap<String, Game> {
    let mut games = BTreeMap::new();
    let Some(list) = payload
        .get("response")
        .and_then(|r| r.get("games"))
        .and_then(|g| g.as_array())
    else {
        return games;
    };
    for item in list {
        let appid = match item.get("appid") {
            Some(serde_json::Value::Number(n)) => n.to_string(),
            Some(serde_json::Value::String(s)) => s.clone(),
            _ => continue,
        };
        let Some(name) = item.get("name").and_then(|n| n.as_str()) else {
            continue;
        };
        if appid.is_empty() || name.is_empty() {
            continue;
        }
        let mut game = steam_game(&appid, name, false);
        game.playtime_minutes = item
            .get("playtime_forever")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        game.last_played = item
            .get("rtime_last_played")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        games.insert(appid, game);
    }
    games
}

/// URL da API Web para a biblioteca completa, se houver conta configurada.
pub fn owned_games_url(config: &Config) -> Option<String> {
    if config.steam_id.is_empty() || config.steam_api_key.is_empty() {
        return None;
    }
    Some(format!(
        "https://api.steampowered.com/IPlayerService/GetOwnedGames/v1/?key={}&steamid={}&include_appinfo=1&include_played_free_games=1&format=json",
        config.steam_api_key, config.steam_id
    ))
}

/// Mescla biblioteca completa (opcional) com instalados locais.
pub fn merge(owned: BTreeMap<String, Game>, installed: BTreeMap<String, Game>) -> Vec<Game> {
    let mut merged = owned;
    for (appid, game) in installed {
        match merged.get_mut(&appid) {
            Some(existing) => {
                existing.installed = game.installed;
                existing.downloading = game.downloading;
                existing.activity = game.activity;
                existing.size_bytes = game.size_bytes;
                existing.local_path = game.local_path;
            }
            None => {
                merged.insert(appid, game);
            }
        }
    }
    let mut games: Vec<Game> = merged.into_values().collect();
    sort_by_title(&mut games);
    games
}

/// Descoberta local (sem rede): só os instalados, sem as
/// ferramentas da Steam (salvo se selecionado nos ajustes).
pub fn discover(config: &Config) -> Vec<Game> {
    let mut games = merge(
        BTreeMap::new(),
        installed_games(&config.expand(&config.steam_path)),
    );
    retain_visible(&mut games, config.show_steam_tools);
    games
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_keyvalues_extrai_pares() {
        let data = parse_keyvalues("\"AppState\"\n{\n\t\"appid\"\t\t\"440\"\n\t\"name\"\t\t\"Team Fortress 2\"\n}");
        assert_eq!(data["appid"], "440");
        assert_eq!(data["name"], "Team Fortress 2");
    }

    #[test]
    fn parse_owned_games_com_playtime() {
        let payload = serde_json::json!({"response": {"games": [
            {"appid": 440, "name": "Team Fortress 2", "playtime_forever": 120, "rtime_last_played": 999},
            {"appid": 0, "name": ""},
            {"name": "Sem appid"}
        ]}});
        let games = parse_owned_games(&payload);
        assert_eq!(games.len(), 1);
        assert_eq!(games["440"].playtime_minutes, 120);
        assert!(!games["440"].installed);
    }

    #[test]
    fn merge_marca_instalado_sem_duplicar() {
        let owned = parse_owned_games(&serde_json::json!({"response": {"games": [
            {"appid": 440, "name": "Team Fortress 2"}
        ]}}));
        let mut installed = BTreeMap::new();
        installed.insert("440".to_string(), steam_game("440", "Team Fortress 2", true));
        let games = merge(owned, installed);
        assert_eq!(games.len(), 1);
        assert!(games[0].installed);
    }

    #[test]
    fn ferramentas_steam_reconhecidas_por_id_e_titulo() {
        for (appid, title) in [
            ("2348590", "Proton 8.0"),
            ("1493710", "Proton Experimental"),
            ("9999999", "Proton 10.0"),
            ("9999998", "Proton Hotfix"),
            ("1628350", "Steam Linux Runtime 3.0 (sniper)"),
            ("9999997", "Steam Runtime"),
            ("228980", "Steamworks Common Redistributables"),
            ("9999996", "Steamworks Common Redistributables"),
        ] {
            assert!(is_steam_tool(appid, title), "{title}");
        }
        for (appid, title) in [
            ("440", "Team Fortress 2"),
            ("1245620", "ELDEN RING"),
            ("9999995", "Protonic Adventure"),
        ] {
            assert!(!is_steam_tool(appid, title), "{title}");
        }
    }

    #[test]
    fn ferramentas_fora_da_biblioteca_salvo_se_selecionado() {
        let mut games = vec![
            steam_game("440", "Team Fortress 2", true),
            steam_game("2348590", "Proton 8.0", true),
            steam_game("228980", "Steamworks Common Redistributables", true),
        ];
        retain_visible(&mut games, false);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].title, "Team Fortress 2");

        let mut games = vec![steam_game("2348590", "Proton 8.0", true)];
        retain_visible(&mut games, true);
        assert_eq!(games.len(), 1, "selecionado nos ajustes: aparece");
    }

    #[test]
    fn instalar_e_pelo_protocolo_da_steam() {
        let game = steam_game("440", "Team Fortress 2", false);
        assert!(game.install_command.join(" ").contains("steam://install/440"));
        assert_eq!(game.primary_action().0, "install");
    }

    #[test]
    fn percentual_do_manifesto_download_e_staging() {
        let data = parse_keyvalues(
            "\"appid\" \"637650\"\n\"BytesToDownload\" \"1000\"\n\"BytesDownloaded\" \"250\"",
        );
        assert_eq!(download_percent(&data), Some(25));
        let data = parse_keyvalues(
            "\"BytesToDownload\" \"1000\"\n\"BytesDownloaded\" \"1000\"\n\
             \"BytesToStage\" \"2000\"\n\"BytesStaged\" \"1500\"",
        );
        assert_eq!(download_percent(&data), Some(75));
        assert_eq!(download_percent(&parse_keyvalues("")), None);
    }

    #[test]
    fn shader_log_progresso_e_conclusao() {
        let log = "[2027-01-01 23:11:34] Starting processing job for app 637650!\n\
                   [2027-01-01 23:12:03] Still replaying 637650 (34%, 2942/136292).\n\
                   [2027-01-01 23:13:04] Still replaying 637650 (49%, 51796/107361).\n";
        let activity = parse_shader_log(log, "637650").expect("preparando");
        assert_eq!(activity.state, "preparing_shaders");
        assert_eq!(activity.percent, Some(49));
        assert_eq!(activity.label, "Preparando shaders… 49%");
        // Outro appid não vaza, nem pedaço de número maior.
        assert!(parse_shader_log(log, "440").is_none());
        let done = format!("{log}[2027-01-01 23:20:00] Finished replay for 637650.\n");
        assert!(parse_shader_log(&done, "637650").is_none(), "concluiu");
    }

    #[test]
    fn content_log_erro_de_espaco_compreensivel() {
        let log = "[2027-01-01 22:06:13] AppID 637650 state changed : Fully Installed,Update Paused,\n\
                   [2027-01-01 22:06:13] [AppID 637650] Update canceled: Failed to preallocate (Not enough disk quota) \"665.74 MB\"\n";
        let activity = parse_content_log(log, "637650").expect("erro");
        assert_eq!(activity.state, "error");
        assert!(activity.message.contains("Sem espaço no disco"), "{}", activity.message);
        assert!(parse_content_log(log, "440").is_none());
    }

    #[test]
    fn desinstalar_e_pelo_protocolo_da_steam() {
        let game = steam_game("637650", "FINAL FANTASY XV", true);
        assert!(game.uninstall_command.join(" ").contains("steam://uninstall/637650"));
        assert!(game.can_uninstall());
    }

    #[test]
    fn url_so_com_conta_configurada() {
        let mut config = Config::default();
        assert!(owned_games_url(&config).is_none());
        config.steam_id = "123".to_string();
        config.steam_api_key = "chave".to_string();
        assert!(owned_games_url(&config).unwrap().contains("steamid=123"));
    }
}
