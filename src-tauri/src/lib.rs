//! Casca Tauri do NexoPlay (etapa 2).
//!
//! Toda a lógica vive em `nexoplay-core`; aqui só ficam os comandos
//! expostos à interface, com o mesmo contrato da API HTTP da v0.1.0:
//! a interface pede a biblioteca, envia só o `id` para abrir um jogo
//! e nunca monta comando algum.

use nexoplay_core::config::Config;
use nexoplay_core::launcher;
use nexoplay_core::library::Library;
use std::sync::Mutex;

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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let library = Library::new(Config::load());
    tauri::Builder::default()
        .manage(AppState {
            library: Mutex::new(library),
        })
        .invoke_handler(tauri::generate_handler![
            get_library,
            refresh_library,
            launch_game,
            get_config,
            update_config
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o NexoPlay");
}
