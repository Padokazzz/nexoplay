//! Casca Tauri do NexoPlay (etapa 2).
//!
//! Toda a lógica vive em `nexoplay-core`; aqui só ficam os comandos
//! expostos à interface, com o mesmo contrato da API HTTP da v0.1.0:
//! a interface pede a biblioteca, envia só o `id` para abrir um jogo
//! e nunca monta comando algum.

mod updater_cmd;

use nexoplay_core::config::Config;
use nexoplay_core::gamepad::{NavAction, PadAxis, PadButton, PadMapper, PadPresence};
use nexoplay_core::launcher;
use nexoplay_core::library::Library;
use nexoplay_core::session::{self, SessionEvent, SessionTracker, WatchStrategy};
use nexoplay_core::{config, power, sunshine};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{Emitter, Manager};

struct ActiveGame {
    id: String,
    title: String,
}

struct AppState {
    library: Mutex<Library>,
    /// Geração do acompanhamento de sessão: lançar outro jogo
    /// aposenta o vigia anterior.
    session_generation: AtomicU64,
    active_game: Mutex<Option<ActiveGame>>,
    update: updater_cmd::SharedUpdate,
}

/// Traz o NexoPlay para a frente, como o botão Home de um
/// console: mostra, desminimiza, reaplica o primeiro plano e
/// foca. Usado pelo atalho no controle e ao fechar o jogo.
fn bring_to_front(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_always_on_top(true);
        let _ = window.set_focus();
    }
}

/// Acompanha o jogo lançado e, quando ele fechar, volta ao
/// NexoPlay com foco no card dele. Sem roubar foco enquanto o
/// jogo estiver aberto; se a fonte não deixar detectar, desiste
/// em silêncio e vale o atalho manual (Guide ou Select+Start).
fn spawn_session_watcher(
    app: tauri::AppHandle,
    generation: u64,
    game_id: String,
    title: String,
    strategy: WatchStrategy,
    child_pid: Option<u32>,
) {
    std::thread::spawn(move || {
        let start = Instant::now();
        let mut tracker = SessionTracker::new(game_id.clone(), 0);
        loop {
            std::thread::sleep(Duration::from_secs(2));
            let state = app.state::<AppState>();
            if state.session_generation.load(Ordering::SeqCst) != generation {
                return; // outro jogo foi lançado: vigia aposentado
            }
            let mut running = session::is_running(&strategy, child_pid);
            if running != Some(true) {
                // Steam preparando shaders ainda é "abrindo":
                // conta como jogo a caminho, não como fechado.
                if let Ok(library) = state.library.lock() {
                    if let Some(game) = library.by_id(&game_id) {
                        if game.activity.state == "preparing_shaders" {
                            running = Some(true);
                        }
                    }
                }
            }
            match tracker.observe(running, start.elapsed().as_millis() as u64) {
                SessionEvent::Finished => {
                    if let Ok(mut active) = state.active_game.lock() {
                        *active = None;
                    }
                    if let Ok(mut library) = state.library.lock() {
                        // Recentes/tempo: uso real até o fechamento.
                        library.record_play(&game_id);
                        library.refresh();
                    }
                    bring_to_front(&app);
                    let _ = app.emit(
                        "game-returned",
                        serde_json::json!({ "id": game_id, "title": title }),
                    );
                    return;
                }
                SessionEvent::Expired => {
                    if let Ok(mut active) = state.active_game.lock() {
                        *active = None;
                    }
                    return;
                }
                _ => {}
            }
        }
    });
}

/// Biblioteca unificada + resumo por fonte (GET /api/games da v0.1.0).
#[tauri::command]
fn get_library(state: tauri::State<'_, AppState>) -> serde_json::Value {
    state.library.lock().unwrap().payload()
}

/// Reescaneia as fontes locais (POST /api/refresh da v0.1.0).
#[tauri::command]
fn refresh_library(state: tauri::State<'_, AppState>) -> serde_json::Value {
    let mut library = state.library.lock().unwrap();
    library.refresh();
    library.payload()
}

/// Capa local de um jogo (ROM) como data URI, pedida pelo id.
/// A interface nunca recebe nem monta caminho de arquivo.
#[tauri::command]
fn get_cover(state: tauri::State<'_, AppState>, id: String) -> serde_json::Value {
    let library = state.library.lock().unwrap();
    serde_json::json!({ "cover": library.cover_data_uri(&id) })
}

/// Progresso atual (downloads, shaders, abrindo), leitura leve
/// para a barra de progresso acompanhar sem reescanear tudo.
#[tauri::command]
fn get_activity(state: tauri::State<'_, AppState>) -> serde_json::Value {
    state.library.lock().unwrap().refresh_activity()
}

/// Alterna favorito pelo id e persiste.
#[tauri::command]
fn toggle_favorite(state: tauri::State<'_, AppState>, id: String) -> serde_json::Value {
    let favorite = state.library.lock().unwrap().toggle_favorite(&id);
    serde_json::json!({ "id": id, "favorite": favorite })
}

/// Cria uma coleção personalizada do usuário.
#[tauri::command]
fn create_collection(state: tauri::State<'_, AppState>, name: String) -> serde_json::Value {
    match state.library.lock().unwrap().create_collection(&name) {
        Ok(created) => serde_json::json!({ "ok": true, "name": created }),
        Err(message) => serde_json::json!({ "ok": false, "message": message }),
    }
}

/// Remove uma coleção pelo nome.
#[tauri::command]
fn delete_collection(state: tauri::State<'_, AppState>, name: String) -> serde_json::Value {
    let removed = state.library.lock().unwrap().delete_collection(&name);
    serde_json::json!({ "ok": removed, "name": name })
}

/// Adiciona ou remove um jogo de uma coleção, só pelo id.
#[tauri::command]
fn toggle_collection_game(
    state: tauri::State<'_, AppState>,
    name: String,
    id: String,
) -> serde_json::Value {
    match state
        .library
        .lock()
        .unwrap()
        .toggle_collection_game(&name, &id)
    {
        Ok(added) => serde_json::json!({ "ok": true, "name": name, "id": id, "added": added }),
        Err(message) => serde_json::json!({ "ok": false, "message": message }),
    }
}

/// Apaga/desinstala pelo id, só com confirmação explícita da
/// interface (o núcleo recusa sem ela).
#[tauri::command]
fn uninstall_game(
    state: tauri::State<'_, AppState>,
    id: String,
    confirmed: bool,
) -> serde_json::Value {
    let mut library = state.library.lock().unwrap();
    let rom_dirs: Vec<std::path::PathBuf> = library
        .config
        .rom_dirs
        .iter()
        .map(|dir| library.config.expand(dir))
        .collect();
    match library.by_id(&id).cloned() {
        Some(game) => {
            let result = launcher::uninstall(&game, &rom_dirs, confirmed);
            if result.ok {
                library.refresh();
            }
            serde_json::to_value(result).unwrap_or_default()
        }
        None => serde_json::json!({
            "ok": false,
            "simulated": false,
            "message": "Jogo não encontrado na biblioteca.",
            "command": "",
        }),
    }
}

/// Abre um jogo pelo id; o comando é o que a fonte montou no núcleo.
#[tauri::command]
fn launch_game(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    state: tauri::State<'_, AppState>,
    id: String,
) -> serde_json::Value {
    let mut library = state.library.lock().unwrap();
    match library.by_id(&id).cloned() {
        Some(game) => {
            let result = launcher::launch(&game);
            if result.ok {
                library.mark_pending(&id, "launching");
                library.record_play(&id);
                // O jogo precisa conseguir ficar na frente.
                let _ = window.set_always_on_top(false);
                if !result.simulated {
                    if let Ok(mut active) = state.active_game.lock() {
                        *active = Some(ActiveGame {
                            id: game.id.clone(),
                            title: game.title.clone(),
                        });
                    }
                    // Ao fechar o jogo, volta ao NexoPlay.
                    let generation =
                        state.session_generation.fetch_add(1, Ordering::SeqCst) + 1;
                    spawn_session_watcher(
                        app,
                        generation,
                        game.id.clone(),
                        game.title.clone(),
                        session::strategy_for(&game),
                        result.pid,
                    );
                }
            }
            serde_json::to_value(result).unwrap_or_default()
        }
        None => serde_json::json!({
            "ok": false,
            "simulated": false,
            "message": "Jogo não encontrado na biblioteca.",
            "command": "",
        }),
    }
}

/// Baixa/instala um jogo pelo id; o meio é o que a fonte montou
/// no núcleo (Steam, Heroic, Lutris). Nunca comando da interface.
#[tauri::command]
fn install_game(
    window: tauri::WebviewWindow,
    state: tauri::State<'_, AppState>,
    id: String,
) -> serde_json::Value {
    let mut library = state.library.lock().unwrap();
    match library.by_id(&id).cloned() {
        Some(game) => {
            let result = launcher::install(&game);
            if result.ok {
                library.mark_pending(&id, "downloading");
            }
            if result.ok {
                let _ = window.set_always_on_top(false);
            }
            serde_json::to_value(result).unwrap_or_default()
        }
        None => serde_json::json!({
            "ok": false,
            "simulated": false,
            "message": "Jogo não encontrado na biblioteca.",
            "command": "",
        }),
    }
}

/// A integração com o Sunshine já está no apps.json local?
fn overlay_installed() -> bool {
    sunshine::find_apps_json(&config::home_dir())
        .map(|path| sunshine::is_installed(&path))
        .unwrap_or(false)
}

/// Config pública + estado real da integração com o Sunshine,
/// para o ajuste refletir o que já está no apps.json ao abrir.
fn config_payload(config: &Config) -> serde_json::Value {
    let installed = overlay_installed();
    let mut payload = config.public_json();
    if let Some(map) = payload.as_object_mut() {
        map.insert(
            "moonlight_overlay".to_string(),
            serde_json::Value::Bool(config.moonlight_overlay || installed),
        );
        map.insert(
            "moonlight_overlay_installed".to_string(),
            serde_json::Value::Bool(installed),
        );
    }
    payload
}

/// Estado atual de energia e sessão: dual boot (somente leitura),
/// jogo aberto e downloads em andamento para avisos na confirmação.
#[tauri::command]
fn get_power_state(state: tauri::State<'_, AppState>) -> serde_json::Value {
    let os = power::TargetOs::current();
    let dual_boot = power::detect_dual_boot(os);
    let active_game = state
        .active_game
        .lock()
        .ok()
        .and_then(|guard| guard.as_ref().map(|g| serde_json::json!({ "id": g.id, "title": g.title })));
    let active_downloads: Vec<String> = state
        .library
        .lock()
        .map(|lib| {
            lib.games
                .iter()
                .filter(|g| {
                    matches!(
                        g.effective_activity().state.as_str(),
                        "downloading" | "preparing_shaders"
                    )
                })
                .map(|g| g.title.clone())
                .collect()
        })
        .unwrap_or_default();
    serde_json::json!({
        "dual_boot": dual_boot,
        "active_game": active_game,
        "active_downloads": active_downloads,
    })
}

/// Executa intenção de energia ou sessão (somente com `confirmed: true`).
#[tauri::command]
fn execute_power_action(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    intent: String,
    confirmed: bool,
) -> serde_json::Value {
    let os = power::TargetOs::current();
    let dual_boot = power::detect_dual_boot(os);
    let env = power::SessionEnv::from_env();
    let result = power::execute_with(&intent, confirmed, os, &dual_boot, &env);
    if result.ok && result.release_topmost {
        // Cede o primeiro plano para a Steam Big Picture; o vigia
        // de gamepad segue ativo para Guide / Select+Start voltar.
        let _ = window.set_always_on_top(false);
    }
    if result.ok && result.exit_app && !result.simulated {
        app.exit(0);
    }
    serde_json::to_value(result).unwrap_or_default()
}

/// Configuração pública, com a chave da Steam sempre mascarada.
#[tauri::command]
fn get_config(state: tauri::State<'_, AppState>) -> serde_json::Value {
    config_payload(&state.library.lock().unwrap().config)
}

/// Atualiza contas/caminhos (lista branca no núcleo) e persiste.
/// Ligar/desligar "abrir por cima da Steam no Moonlight" grava a
/// integração no apps.json do Sunshine local; se não der, a opção
/// volta ao estado anterior e o erro volta para a interface.
#[tauri::command]
fn update_config(
    state: tauri::State<'_, AppState>,
    values: serde_json::Value,
) -> serde_json::Value {
    let mut library = state.library.lock().unwrap();
    let was_on = library.config.moonlight_overlay || overlay_installed();
    library.config.update(&values);
    let mut overlay_error: Option<String> = None;
    let mut overlay_message: Option<String> = None;
    if library.config.moonlight_overlay != was_on {
        let result = match sunshine::find_apps_json(&config::home_dir()) {
            Some(path) if library.config.moonlight_overlay => {
                let exe = std::env::current_exe()
                    .unwrap_or_else(|_| std::path::PathBuf::from("nexoplay"));
                sunshine::enable(&path, &exe)
            }
            Some(path) => sunshine::disable(&path),
            None => Err(
                "Não encontrei o apps.json do Sunshine nesta máquina. \
                 Abra o Sunshine uma vez e tente de novo."
                    .to_string(),
            ),
        };
        match result {
            Ok(message) => overlay_message = Some(message),
            Err(error) => {
                library.config.moonlight_overlay = was_on;
                overlay_error = Some(error);
            }
        }
    }
    let _ = library.config.save();
    library.refresh();
    let mut payload = config_payload(&library.config);
    if let Some(map) = payload.as_object_mut() {
        if let Some(error) = overlay_error {
            map.insert(
                "moonlight_overlay_error".to_string(),
                serde_json::Value::String(error),
            );
        }
        if let Some(message) = overlay_message {
            map.insert(
                "moonlight_overlay_message".to_string(),
                serde_json::Value::String(message),
            );
        }
    }
    payload
}

/// Traduz um botão do gilrs para o vocabulário do núcleo.
fn pad_button(button: gilrs::Button) -> Option<PadButton> {
    use gilrs::Button;
    match button {
        Button::DPadLeft => Some(PadButton::DPadLeft),
        Button::DPadRight => Some(PadButton::DPadRight),
        Button::DPadUp => Some(PadButton::DPadUp),
        Button::DPadDown => Some(PadButton::DPadDown),
        Button::South => Some(PadButton::South),
        Button::East => Some(PadButton::East),
        // Y / Triangle abre o painel de filtros.
        Button::North => Some(PadButton::North),
        // No gilrs, LeftTrigger/RightTrigger são os bumpers (LB/RB)
        // e LeftTrigger2/RightTrigger2 os gatilhos analógicos.
        // Aceitamos os dois: controle virtual do Moonlight pode
        // entregar LB/RB como gatilho, e era o defeito relatado.
        Button::LeftTrigger => Some(PadButton::LeftBumper),
        Button::RightTrigger => Some(PadButton::RightBumper),
        Button::LeftTrigger2 => Some(PadButton::LeftTrigger),
        Button::RightTrigger2 => Some(PadButton::RightTrigger),
        // Guide/Home/Xbox volta ao NexoPlay; Select+Start juntos
        // são a reserva quando o Guide é interceptado.
        Button::Mode => Some(PadButton::Guide),
        Button::Select => Some(PadButton::Select),
        Button::Start => Some(PadButton::Start),
        _ => None,
    }
}

/// Leitura nativa de gamepad (gilrs: evdev no Linux, IOKit no
/// macOS, XInput/WGI no Windows). A Gamepad API do WebKitGTK é
/// fraca no Linux, então quem navega é este fio, emitindo
/// "gamepad-nav" com a ação pronta para a interface.
fn spawn_gamepad_thread(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        let mut gilrs = match gilrs::Gilrs::new() {
            Ok(gilrs) => gilrs,
            Err(error) => {
                eprintln!("NexoPlay: gamepad nativo indisponível: {error}");
                return;
            }
        };
        let start = Instant::now();
        let now_ms = |start: Instant| start.elapsed().as_millis() as u64;
        let mut mapper = PadMapper::new();
        let mut trigger_down = (false, false);
        // O gamepad virtual do Moonlight/Sunshine costuma ser
        // criado depois que o NexoPlay abriu, e o hotplug do
        // gilrs nem sempre percebe: sem revarredura, o controle
        // só funcionava reiniciando a sessão do homelab.
        let mut presence = PadPresence::new();
        let mut last_status_check_ms = 0u64;
        let emit = |app: &tauri::AppHandle, actions: Vec<NavAction>| {
            for action in actions {
                if action == NavAction::Home {
                    // A janela pode estar atrás do jogo: quem
                    // traz para a frente é a casca, não a tela.
                    bring_to_front(app);
                }
                let _ = app.emit("gamepad-nav", action.as_str());
            }
        };
        loop {
            while let Some(event) = gilrs.next_event() {
                let now = now_ms(start);
                match event.event {
                    gilrs::EventType::ButtonPressed(button, _) => {
                        if let Some(button) = pad_button(button) {
                            emit(&app, mapper.button_pressed(button, now));
                        }
                    }
                    gilrs::EventType::ButtonReleased(button, _) => {
                        if let Some(button) = pad_button(button) {
                            mapper.button_released(button);
                        }
                    }
                    gilrs::EventType::AxisChanged(axis, value, _) => {
                        // Gatilhos analógicos como eixo (LeftZ/RightZ):
                        // cruzar metade do curso rola listas longas e
                        // soltar interrompe a repetição.
                        match axis {
                            gilrs::Axis::LeftZ => {
                                let down = value > 0.5;
                                if down && !trigger_down.0 {
                                    emit(&app, mapper.button_pressed(
                                        PadButton::LeftTrigger, now));
                                } else if !down && trigger_down.0 {
                                    mapper.button_released(PadButton::LeftTrigger);
                                }
                                trigger_down.0 = down;
                                continue;
                            }
                            gilrs::Axis::RightZ => {
                                let down = value > 0.5;
                                if down && !trigger_down.1 {
                                    emit(&app, mapper.button_pressed(
                                        PadButton::RightTrigger, now));
                                } else if !down && trigger_down.1 {
                                    mapper.button_released(PadButton::RightTrigger);
                                }
                                trigger_down.1 = down;
                                continue;
                            }
                            _ => {}
                        }
                        let axis = match axis {
                            gilrs::Axis::LeftStickX => Some(PadAxis::LeftStickX),
                            // gilrs: para cima é positivo; o núcleo usa
                            // a convenção da tela (para cima negativo).
                            gilrs::Axis::LeftStickY => Some(PadAxis::LeftStickY),
                            gilrs::Axis::RightStickY => Some(PadAxis::RightStickY),
                            _ => None,
                        };
                        if let Some(axis) = axis {
                            let value = if matches!(axis, PadAxis::LeftStickY | PadAxis::RightStickY) {
                                -value
                            } else {
                                value
                            };
                            emit(&app, mapper.axis_changed(axis, value, now));
                        }
                    }
                    gilrs::EventType::Connected => {
                        presence.note_hotplug_event(now);
                        last_status_check_ms = 0;
                    }
                    gilrs::EventType::Disconnected => {
                        mapper.reset();
                        trigger_down = (false, false);
                        presence.note_hotplug_event(now);
                        last_status_check_ms = 0;
                    }
                    _ => {}
                }
            }
            let now = now_ms(start);
            // Estado do controle para o indicador da interface,
            // conferido 2x por segundo e logo após hotplug.
            if now.saturating_sub(last_status_check_ms) >= 500 {
                last_status_check_ms = now;
                if let Some(connected) = presence.observe(gilrs.gamepads().count()) {
                    let _ = app.emit("gamepad-status", connected);
                }
            }
            // Sem nenhum controle, revarre os dispositivos de
            // tempos em tempos recriando a leitura: é o que
            // enxerga o gamepad virtual criado depois da
            // abertura. Com controle em uso, nunca revarre,
            // para não derrubar LB/RB/Guide nem duplicar evento.
            if presence.should_rescan(now) {
                match gilrs::Gilrs::new() {
                    Ok(fresh) => {
                        gilrs = fresh;
                        mapper.reset();
                        trigger_down = (false, false);
                        last_status_check_ms = 0;
                    }
                    Err(error) => {
                        eprintln!(
                            "NexoPlay: revarredura de gamepad falhou: {error}"
                        );
                    }
                }
            }
            emit(&app, mapper.tick(now_ms(start)));
            std::thread::sleep(Duration::from_millis(16));
        }
    });
}

#[tauri::command]
async fn check_updates(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    manual: bool,
) -> Result<serde_json::Value, String> {
    let version = app.package_info().version.to_string();
    let shared = state.update.clone();
    let status = tauri::async_runtime::spawn_blocking(move || {
        updater_cmd::check_updates_sync(&shared, &version, manual)
    })
    .await
    .map_err(|e| format!("Falha ao verificar atualizações: {e}"))?;
    Ok(serde_json::to_value(status).unwrap_or_default())
}

#[tauri::command]
fn get_update_status(state: tauri::State<'_, AppState>) -> serde_json::Value {
    let st = state.update.lock().unwrap().clone();
    serde_json::to_value(st).unwrap_or_default()
}

#[tauri::command]
fn start_update(state: tauri::State<'_, AppState>, confirmed: bool) -> serde_json::Value {
    let st = updater_cmd::start_update_async(state.update.clone(), confirmed);
    serde_json::to_value(st).unwrap_or_default()
}

#[tauri::command]
fn open_release_page(state: tauri::State<'_, AppState>) -> serde_json::Value {
    let url = state
        .update
        .lock()
        .unwrap()
        .release_url
        .clone()
        .unwrap_or_else(|| nexoplay_core::updater::GITHUB_RELEASES_PAGE.to_string());
    match updater_cmd::open_url(&url) {
        Ok(()) => serde_json::json!({ "ok": true }),
        Err(message) => serde_json::json!({ "ok": false, "message": message }),
    }
}

#[tauri::command]
fn restart_app(app: tauri::AppHandle, confirmed: bool) -> serde_json::Value {
    if !confirmed {
        return serde_json::json!({
            "ok": false,
            "message": "Confirmação obrigatória para reiniciar o NexoPlay."
        });
    }
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).spawn();
    }
    app.exit(0);
    serde_json::json!({ "ok": true })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let library = Library::new(Config::load());
    let shared_update = std::sync::Arc::new(Mutex::new(
        updater_cmd::UpdateStatus::initial(env!("CARGO_PKG_VERSION")),
    ));
    let setup_update = shared_update.clone();
    tauri::Builder::default()
        .setup(move |app| {
            if let Ok(mut st) = setup_update.lock() {
                st.current_version = app.package_info().version.to_string();
            }
            spawn_gamepad_thread(app.handle().clone());
            // Primeiro plano ao abrir (por cima da Steam); ao
            // lançar um jogo, o always-on-top é solto.
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_always_on_top(true);
                let _ = window.set_focus();
            }
            Ok(())
        })
        .manage(AppState {
            library: Mutex::new(library),
            session_generation: AtomicU64::new(0),
            active_game: Mutex::new(None),
            update: shared_update,
        })
        .invoke_handler(tauri::generate_handler![
            get_library,
            refresh_library,
            get_cover,
            get_activity,
            toggle_favorite,
            create_collection,
            delete_collection,
            toggle_collection_game,
            launch_game,
            install_game,
            uninstall_game,
            get_power_state,
            execute_power_action,
            get_config,
            update_config,
            check_updates,
            get_update_status,
            start_update,
            open_release_page,
            restart_app
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o NexoPlay");
}
