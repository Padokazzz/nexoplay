//! Testes de integração do núcleo: monta uma "casa" falsa com dados
//! locais de Steam, Heroic, Lutris, Hydra e ROMs e confere a
//! biblioteca unificada, o resumo e a abertura simulada.

use nexoplay_core::config::Config;
use nexoplay_core::launcher;
use nexoplay_core::library::Library;
use std::path::PathBuf;

fn fixture_home(nome: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("nexoplay-it-{}-{nome}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);

    // Steam: uma biblioteca extra via libraryfolders.vdf + manifesto.
    let steamapps = root.join("steam/steamapps");
    std::fs::create_dir_all(&steamapps).unwrap();
    std::fs::write(
        steamapps.join("libraryfolders.vdf"),
        "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"STEAM_ROOT\"\n\t}\n}",
    )
    .unwrap();
    std::fs::write(
        steamapps.join("appmanifest_440.acf"),
        "\"AppState\"\n{\n\t\"appid\"\t\t\"440\"\n\t\"name\"\t\t\"Team Fortress 2\"\n}",
    )
    .unwrap();

    // Ferramenta da Steam instalada junto: não é jogo.
    std::fs::write(
        steamapps.join("appmanifest_2348590.acf"),
        "\"AppState\"\n{\n\t\"appid\"\t\t\"2348590\"\n\t\"name\"\t\t\"Proton 8.0\"\n}",
    )
    .unwrap();

    // Heroic: biblioteca Epic com um instalado e um não instalado.
    let heroic = root.join("heroic/store_cache");
    std::fs::create_dir_all(&heroic).unwrap();
    std::fs::write(
        heroic.join("legendary_library.json"),
        r#"{"library": [
            {"app_name": "abc", "title": "Alan Wake 2", "is_installed": false},
            {"app_name": "def", "title": "Control", "is_installed": true}
        ]}"#,
    )
    .unwrap();

    // Lutris: pga.db somente leitura com um jogo Ubisoft.
    let lutris = root.join("lutris");
    std::fs::create_dir_all(&lutris).unwrap();
    {
        let conn = rusqlite::Connection::open(lutris.join("pga.db")).unwrap();
        conn.execute_batch(
            "CREATE TABLE games (name TEXT, slug TEXT, installed INTEGER, runner TEXT, playtime REAL, lastplayed INTEGER);
             INSERT INTO games VALUES ('Far Cry 6', 'far-cry-6', 1, 'ubisoft', 2.5, 1700000000);",
        )
        .unwrap();
    }

    // Hydra: JSON aninhado com download concluído.
    let hydra = root.join("hydra");
    std::fs::create_dir_all(&hydra).unwrap();
    std::fs::write(
        hydra.join("library.json"),
        r#"{"games": [{"title": "The Witcher 3", "objectId": "w3", "downloaded": true}]}"#,
    )
    .unwrap();

    // ROMs: pasta por console no padrão EmuDeck.
    let ps2 = root.join("roms/ps2");
    std::fs::create_dir_all(&ps2).unwrap();
    std::fs::write(ps2.join("God of War II (USA).iso"), b"iso").unwrap();
    std::fs::write(ps2.join("leia-me.txt"), b"ignorar").unwrap();
    // Capa local da ROM, na mídia ao lado das ROMs.
    let covers = root.join("roms/ps2/media/covers");
    std::fs::create_dir_all(&covers).unwrap();
    std::fs::write(covers.join("God of War II.png"), b"\x89PNG-capa").unwrap();

    root
}

fn config_for(root: &PathBuf) -> Config {
    let mut config = Config::default();
    config.steam_path = root.join("steam").to_string_lossy().to_string();
    config.heroic_path = root.join("heroic").to_string_lossy().to_string();
    config.lutris_path = root.join("lutris").to_string_lossy().to_string();
    config.hydra_path = root.join("hydra").to_string_lossy().to_string();
    config.rom_dirs = vec![root.join("roms").to_string_lossy().to_string()];
    config
}

#[test]
fn biblioteca_unifica_as_cinco_fontes() {
    let root = fixture_home("biblioteca");
    let library = Library::new(config_for(&root));
    assert!(!library.is_demo);
    assert_eq!(library.games.len(), 6, "jogos: {:?}", library.games);

    let steam = library.by_id("steam:440").expect("steam presente");
    assert!(steam.installed);
    assert_eq!(steam.launch_command, vec!["steam", "-applaunch", "440"]);

    let heroic = library.by_id("heroic:epic:abc").expect("heroic presente");
    assert!(!heroic.installed, "navegar sem instalar");
    assert!(heroic.launch_command.join(" ").contains("heroic://launch"));
    assert!(heroic.launch_command.join(" ").contains("runner=legendary"));
    assert_eq!(heroic.primary_action(), ("install", "Baixar e instalar".to_string(), true));
    assert!(!heroic.install_command.is_empty());

    // Steam instala pelo protocolo dela; instalado joga direto.
    assert!(steam.install_command.join(" ").contains("steam://install/440"));
    assert_eq!(steam.primary_action().0, "play");
    let payload_heroic = library.payload()["games"]
        .as_array().unwrap().iter()
        .find(|g| g["id"] == "heroic:epic:abc").unwrap().clone();
    assert_eq!(payload_heroic["primary_action"], "install");
    assert!(payload_heroic.get("install_command").is_none());

    let lutris = library.by_id("lutris:far-cry-6").expect("lutris presente");
    assert!(lutris.installed);
    assert_eq!(lutris.playtime_minutes, 150);

    let hydra = library.by_id("hydra:w3").expect("hydra presente");
    assert!(hydra.installed);

    let rom = library
        .games
        .iter()
        .find(|g| g.source == "roms")
        .expect("rom presente");
    assert_eq!(rom.title, "God of War II");
    assert_eq!(rom.platform, "PlayStation 2");
    assert!(rom.launch_command[0].contains("pcsx2"));

    // Proton fora da biblioteca por padrão.
    assert!(library.by_id("steam:2348590").is_none(), "ferramenta oculta");

    // Capa da ROM encontrada localmente e servida pelo id, sem
    // expor caminho de arquivo no payload.
    assert!(!rom.cover_path.is_empty());
    let payload = library.payload();
    let rom_json = payload["games"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["source"] == "roms")
        .unwrap();
    assert_eq!(rom_json["has_local_cover"], true);
    assert!(rom_json.get("cover_path").is_none());
    let uri = library.cover_data_uri(&rom.id).expect("data URI da capa");
    assert!(uri.starts_with("data:image/png;base64,"), "{uri}");

    let summary = library.summary();
    assert_eq!(summary["total"], 6);
    assert_eq!(summary["sources"].as_array().unwrap().len(), 5);
}

#[test]
fn ferramentas_steam_aparecem_quando_selecionado() {
    let root = fixture_home("ferramentas");
    let mut config = config_for(&root);
    config.show_steam_tools = true;
    let library = Library::new(config);
    let proton = library.by_id("steam:2348590").expect("proton visível");
    assert_eq!(proton.title, "Proton 8.0");
    assert_eq!(library.games.len(), 7);
}

#[test]
fn sem_fontes_cai_para_demonstracao_rotulada() {
    let mut config = Config::default();
    config.steam_path = "/nao/existe".to_string();
    config.heroic_path = "/nao/existe".to_string();
    config.lutris_path = "/nao/existe".to_string();
    config.hydra_path = "/nao/existe".to_string();
    config.rom_dirs = vec!["/nao/existe".to_string()];
    let library = Library::new(config);
    assert!(library.is_demo);
    assert_eq!(library.games.len(), 12);
    let result = launcher::launch(&library.games[0]);
    assert!(result.ok && result.simulated);
}

#[test]
fn config_roundtrip_com_permissao_e_mascara() {
    let root = fixture_home("config");
    let path = root.join("config.json");
    let mut config = config_for(&root);
    config.steam_id = "7656119".to_string();
    config.steam_api_key = "chave-secreta".to_string();
    config.save_to(&path).unwrap();

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }

    let loaded = Config::load_from(&path);
    assert_eq!(loaded.steam_id, "7656119");
    assert_eq!(loaded.public_json()["steam_api_key"], "********");
}

#[test]
fn progresso_download_shaders_favoritos_e_recentes() {
    let root = fixture_home("progresso");
    // Jogo Steam baixando, com percentual no manifesto.
    let steamapps = root.join("steam/steamapps");
    std::fs::write(
        steamapps.join("appmanifest_637650.acf"),
        "\"AppState\"\n{\n\t\"appid\"\t\t\"637650\"\n\t\"name\"\t\t\"FINAL FANTASY XV\"\n\
         \t\"StateFlags\"\t\t\"1026\"\n\t\"SizeOnDisk\"\t\t\"85899345920\"\n\
         \t\"BytesToDownload\"\t\t\"1000\"\n\t\"BytesDownloaded\"\t\t\"490\"\n}",
    )
    .unwrap();
    // TF2 preparando shaders, progresso no log recente.
    let logs = root.join("steam/logs");
    std::fs::create_dir_all(&logs).unwrap();
    std::fs::write(
        logs.join("shader_log.txt"),
        "[2027-01-01 23:13:04] Still replaying 440 (49%, 51796/107361).\n",
    )
    .unwrap();

    let mut config = config_for(&root);
    config.favorites = vec!["steam:440".to_string()];
    config.play_history.insert("steam:440".to_string(), 1_900_000_000);
    config.sort_order = "recent".to_string();
    let mut library = Library::new(config);

    let ffxv = library.by_id("steam:637650").expect("ffxv presente");
    assert_eq!(ffxv.activity.state, "downloading");
    assert_eq!(ffxv.activity.percent, Some(49));
    assert_eq!(ffxv.size_label().as_deref(), Some("80,0 GB"));
    assert!(ffxv.can_uninstall() || !ffxv.installed);

    let tf2 = library.by_id("steam:440").expect("tf2 presente");
    assert_eq!(tf2.activity.state, "preparing_shaders");
    assert_eq!(tf2.activity.percent, Some(49));
    assert!(tf2.favorite);
    assert_eq!(library.recent_ids(1), vec!["steam:440".to_string()]);
    assert_eq!(library.games[0].id, "steam:440", "recentes primeiro");

    let payload = library.refresh_activity();
    assert_eq!(payload["active"], true);
    let activities = payload["activities"].as_array().unwrap();
    let ffxv_activity = activities
        .iter()
        .find(|a| a["id"] == "steam:637650")
        .expect("atividade do ffxv");
    assert_eq!(ffxv_activity["activity"]["label"], "Baixando… 49%");
    assert_eq!(ffxv_activity["primary_enabled"], false);

    // Jogar marca "Abrindo…" na hora.
    library.mark_pending("lutris:far-cry-6", "launching");
    let payload = library.activity_payload();
    let far_cry = payload["activities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == "lutris:far-cry-6")
        .expect("atividade do far cry")
        .clone();
    assert_eq!(far_cry["activity"]["state"], "launching");
}

#[test]
fn colecoes_e_deteccao_de_fontes_no_payload() {
    let root = fixture_home("colecoes");
    let mut library = Library::new(config_for(&root));

    let name = library.create_collection("Favoritos de Sofá").unwrap();
    assert_eq!(name, "Favoritos de Sofá");
    assert!(library
        .toggle_collection_game("Favoritos de Sofá", "steam:440")
        .unwrap());

    let payload = library.payload();
    assert_eq!(
        payload["collections"]["Favoritos de Sofá"],
        serde_json::json!(["steam:440"])
    );
    let sources = payload["summary"]["sources"].as_array().unwrap();
    assert!(sources.iter().all(|s| s["detected"] == true));
}

#[test]
fn energia_recusa_sem_confirmacao_e_simula_com_dry_run() {
    use nexoplay_core::power::{execute_with, DualBootInfo, SessionEnv, TargetOs};

    std::env::set_var("NEXOPLAY_DRY_RUN", "1");
    let env = SessionEnv::default();
    let db = DualBootInfo::default();

    let unconfirmed = execute_with("shutdown", false, TargetOs::Linux, &db, &env);
    assert!(!unconfirmed.ok);

    let steam = execute_with("return_to_steam", true, TargetOs::Linux, &db, &env);
    assert!(steam.ok);
    assert!(steam.release_topmost);
    assert!(!steam.exit_app);

    let exit = execute_with("exit_app", true, TargetOs::Linux, &db, &env);
    assert!(exit.ok);
    assert!(exit.exit_app);
    std::env::remove_var("NEXOPLAY_DRY_RUN");
}

#[test]
fn atualizacao_github_decide_asset_e_plano_sem_rede() {
    use nexoplay_core::updater::{
        decide_install_plan, evaluate_update, package_format_of, PackageFormat, PlatformTarget,
        TargetOs, UpdateDecision,
    };

    let fake_api = r#"[
      {
        "tag_name": "v0.4.0-teste",
        "name": "NexoPlay 0.4.0",
        "body": "Novidades da versão",
        "html_url": "https://github.com/Padokazzz/nexoplay/releases/tag/v0.4.0-teste",
        "draft": false,
        "prerelease": true,
        "assets": [
          { "name": "nexoplay-0.4.0-1.x86_64.rpm", "browser_download_url": "https://example.com/app.rpm", "size": 2048 }
        ]
      }
    ]"#;

    let target = PlatformTarget {
        os: TargetOs::Linux,
        arch: "x86_64".into(),
        linux_pkg: Some(PackageFormat::Rpm),
    };
    let decision = evaluate_update("0.3.8", fake_api, &target);
    match decision {
        UpdateDecision::Available {
            latest_version,
            asset,
            ..
        } => {
            assert_eq!(latest_version, "0.4.0-teste");
            let asset = asset.expect("asset RPM");
            let format = package_format_of(&asset.name);
            let plan = decide_install_plan("/tmp/app.rpm", format, TargetOs::Linux);
            assert_eq!(plan.primary_command[0], "pkexec");
            assert!(plan.fallback_open_command.is_some());
        }
        other => panic!("esperava Available, veio {other:?}"),
    }
}
