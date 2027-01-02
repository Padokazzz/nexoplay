//! Casca Tauri do NexoPlay (etapa 2).
//!
//! Toda a lógica vive em `nexoplay-core`; aqui só ficam os comandos
//! expostos à interface, com o mesmo contrato da API HTTP da v0.1.0:
//! a interface pede a biblioteca, envia só o `id` para abrir um jogo
//! e nunca monta comando algum.

use nexoplay_core::config::Config;
use nexoplay_core::gamepad::{NavAction, PadAxis, PadButton, PadMapper};
use nexoplay_core::launcher;
use nexoplay_core::library::Library;
use nexoplay_core::{config, sunshine};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{Emitter, Manager};

struct AppState {
    library: Mutex<Library>,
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
            }
            if result.ok {
                // O jogo precisa conseguir ficar na frente.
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
        // No gilrs, LeftTrigger/RightTrigger são os bumpers (LB/RB)
        // e LeftTrigger2/RightTrigger2 os gatilhos analógicos.
        // Aceitamos os dois: controle virtual do Moonlight pode
        // entregar LB/RB como gatilho, e era o defeito relatado.
        Button::LeftTrigger => Some(PadButton::LeftBumper),
        Button::RightTrigger => Some(PadButton::RightBumper),
        Button::LeftTrigger2 => Some(PadButton::LeftTrigger),
        Button::RightTrigger2 => Some(PadButton::RightTrigger),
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
        let emit = |app: &tauri::AppHandle, actions: Vec<NavAction>| {
            for action in actions {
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
                        // cruzar metade do curso troca de seção.
                        match axis {
                            gilrs::Axis::LeftZ => {
                                let down = value > 0.5;
                                if down && !trigger_down.0 {
                                    emit(&app, mapper.button_pressed(
                                        PadButton::LeftTrigger, now));
                                }
                                trigger_down.0 = down;
                                continue;
                            }
                            gilrs::Axis::RightZ => {
                                let down = value > 0.5;
                                if down && !trigger_down.1 {
                                    emit(&app, mapper.button_pressed(
                                        PadButton::RightTrigger, now));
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
                            _ => None,
                        };
                        if let Some(axis) = axis {
                            let value = if axis == PadAxis::LeftStickY {
                                -value
                            } else {
                                value
                            };
                            emit(&app, mapper.axis_changed(axis, value, now));
                        }
                    }
                    gilrs::EventType::Disconnected => mapper.reset(),
                    _ => {}
                }
            }
            emit(&app, mapper.tick(now_ms(start)));
            std::thread::sleep(Duration::from_millis(16));
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let library = Library::new(Config::load());
    tauri::Builder::default()
        .setup(|app| {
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
        })
        .invoke_handler(tauri::generate_handler![
            get_library,
            refresh_library,
            get_cover,
            get_activity,
            toggle_favorite,
            launch_game,
            install_game,
            uninstall_game,
            get_config,
            update_config
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o NexoPlay");
}
