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
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::Emitter;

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

/// Abre um jogo pelo id; o comando é o que a fonte montou no núcleo.
#[tauri::command]
fn launch_game(state: tauri::State<'_, AppState>, id: String) -> serde_json::Value {
    let library = state.library.lock().unwrap();
    match library.by_id(&id) {
        Some(game) => serde_json::to_value(launcher::launch(game)).unwrap_or_default(),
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
fn install_game(state: tauri::State<'_, AppState>, id: String) -> serde_json::Value {
    let library = state.library.lock().unwrap();
    match library.by_id(&id) {
        Some(game) => serde_json::to_value(launcher::install(game)).unwrap_or_default(),
        None => serde_json::json!({
            "ok": false,
            "simulated": false,
            "message": "Jogo não encontrado na biblioteca.",
            "command": "",
        }),
    }
}

/// Configuração pública, com a chave da Steam sempre mascarada.
#[tauri::command]
fn get_config(state: tauri::State<'_, AppState>) -> serde_json::Value {
    state.library.lock().unwrap().config.public_json()
}

/// Atualiza contas/caminhos (lista branca no núcleo) e persiste.
#[tauri::command]
fn update_config(
    state: tauri::State<'_, AppState>,
    values: serde_json::Value,
) -> serde_json::Value {
    let mut library = state.library.lock().unwrap();
    library.config.update(&values);
    let _ = library.config.save();
    library.refresh();
    library.config.public_json()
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
        // No gilrs, LeftTrigger/RightTrigger são os bumpers (LB/RB);
        // os gatilhos analógicos são LeftTrigger2/RightTrigger2.
        Button::LeftTrigger => Some(PadButton::LeftBumper),
        Button::RightTrigger => Some(PadButton::RightBumper),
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
            Ok(())
        })
        .manage(AppState {
            library: Mutex::new(library),
        })
        .invoke_handler(tauri::generate_handler![
            get_library,
            refresh_library,
            get_cover,
            launch_game,
            install_game,
            get_config,
            update_config
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o NexoPlay");
}
