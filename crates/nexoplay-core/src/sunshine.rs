//! Integração opcional com o Sunshine local: ao abrir o
//! "Steam Big Picture" pelo Moonlight, o NexoPlay sobe por cima,
//! em primeiro plano, sem script manual.
//!
//! A edição do `apps.json` é cirúrgica: só acrescenta (ou remove)
//! a nossa entrada em `detached`, identificada por um marcador,
//! faz backup antes da primeira alteração e nunca toca nos apps
//! alheios. Arquivo ausente ou JSON inválido vira erro honesto.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Marcador da entrada que o NexoPlay acrescenta ao `detached`.
pub const MARKER: &str = "nexoplay-moonlight-overlay";

/// Caminhos usuais do `apps.json` do Sunshine, por sistema e
/// formato de instalação, relativos ao diretório pessoal.
pub fn apps_json_candidates(home: &Path) -> Vec<PathBuf> {
    vec![
        home.join(".config/sunshine/apps.json"),
        home.join(".var/app/dev.lizardbyte.app.Sunshine/config/sunshine/apps.json"),
        home.join("Library/Application Support/Sunshine/apps.json"),
        home.join("AppData/Roaming/Sunshine/apps.json"),
        PathBuf::from("C:/Program Files/Sunshine/config/apps.json"),
    ]
}

/// Primeiro `apps.json` que existir nesta máquina.
pub fn find_apps_json(home: &Path) -> Option<PathBuf> {
    apps_json_candidates(home).into_iter().find(|p| p.is_file())
}

/// Comando que o Sunshine roda (destacado) para subir o NexoPlay
/// por cima da Steam, com pequeno atraso. Ele REINICIA o NexoPlay:
/// uma instância antiga escondida atrás da Steam foi o defeito
/// real no teste — a guarda "só abre se não estiver rodando"
/// mantinha justamente a janela escondida.
pub fn overlay_command(exe: &Path) -> String {
    #[cfg(windows)]
    {
        format!(
            "cmd /c \"timeout /t 4 /nobreak >nul && taskkill /IM nexoplay.exe /F >nul 2>&1 & start \\\"\\\" \\\"{}\\\"\" rem {MARKER}",
            exe.display()
        )
    }
    #[cfg(not(windows))]
    {
        let exe = exe.display().to_string().replace('\'', "'\\''");
        format!(
            "setsid sh -c \"sleep 4; pkill -x nexoplay; sleep 1; exec '{exe}'\" # {MARKER}"
        )
    }
}

/// A entrada é nossa? Vale o marcador atual e também as formas
/// manuais antigas (pgrep/pkill + nexoplay), para reconhecer e
/// poder remover o que foi acrescentado na mão.
fn is_our_entry(entry: &Value) -> bool {
    let Some(text) = entry.as_str() else { return false };
    text.contains(MARKER)
        || ((text.contains("pgrep") || text.contains("pkill"))
            && text.to_lowercase().contains("nexoplay"))
}

fn detached_mut(app: &mut Value) -> Option<&mut Vec<Value>> {
    let obj = app.as_object_mut()?;
    let detached = obj
        .entry("detached".to_string())
        .or_insert_with(|| Value::Array(Vec::new()));
    if !detached.is_array() {
        *detached = Value::Array(Vec::new());
    }
    detached.as_array_mut()
}

/// Remove só as nossas entradas de todos os apps. Devolve quantas
/// saíram. Um app "NexoPlay" que ficar vazio (criado por nós) é
/// removido junto; apps alheios nunca são apagados.
fn remove_our_entries(root: &mut Value) -> usize {
    let Some(apps) = root.get_mut("apps").and_then(Value::as_array_mut) else {
        return 0;
    };
    let mut removed = 0;
    for app in apps.iter_mut() {
        if let Some(detached) = app.get_mut("detached").and_then(Value::as_array_mut) {
            let before = detached.len();
            detached.retain(|entry| !is_our_entry(entry));
            removed += before - detached.len();
        }
    }
    apps.retain(|app| {
        let is_nexoplay = app.get("name").and_then(Value::as_str) == Some("NexoPlay");
        let empty = app
            .get("detached")
            .and_then(Value::as_array)
            .map(|d| d.is_empty())
            .unwrap_or(true);
        !(is_nexoplay && empty && removed > 0)
    });
    removed
}

/// A integração já está presente neste `apps.json`?
pub fn is_installed(path: &Path) -> bool {
    let Ok(root) = read_apps(path) else { return false };
    root.get("apps")
        .and_then(Value::as_array)
        .map(|apps| {
            apps.iter().any(|app| {
                app.get("detached")
                    .and_then(Value::as_array)
                    .map(|d| d.iter().any(is_our_entry))
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false)
}

fn read_apps(path: &Path) -> Result<Value, String> {
    let text = std::fs::read_to_string(path).map_err(|_| {
        format!(
            "Não encontrei o apps.json do Sunshine em {}. \
             Abra o Sunshine uma vez nesta máquina e tente de novo.",
            path.display()
        )
    })?;
    let root: Value = serde_json::from_str(&text).map_err(|_| {
        format!(
            "O arquivo {} do Sunshine não é um JSON válido; nada foi alterado.",
            path.display()
        )
    })?;
    if !root.is_object() || !root.get("apps").map(Value::is_array).unwrap_or(false) {
        return Err(format!(
            "O arquivo {} do Sunshine não tem a lista de apps esperada; nada foi alterado.",
            path.display()
        ));
    }
    Ok(root)
}

fn write_apps(path: &Path, root: &Value) -> Result<(), String> {
    // Backup antes da primeira alteração; nunca sobrescreve um
    // backup já existente (ele guarda o arquivo original).
    let backup = path.with_extension("json.nexoplay.bak");
    if !backup.exists() {
        std::fs::copy(path, &backup)
            .map_err(|e| format!("Não consegui fazer backup do apps.json: {e}"))?;
    }
    let text = serde_json::to_string_pretty(root).unwrap_or_default() + "\n";
    std::fs::write(path, text)
        .map_err(|e| format!("Não consegui gravar o apps.json do Sunshine: {e}"))
}

/// Liga a integração: acrescenta o lançamento do NexoPlay ao app
/// Steam Big Picture (ou cria um app NexoPlay, se ele não existir).
/// Idempotente: ligar de novo não duplica a entrada.
pub fn enable(path: &Path, exe: &Path) -> Result<String, String> {
    let mut root = read_apps(path)?;
    remove_our_entries(&mut root);
    let apps = root
        .get_mut("apps")
        .and_then(Value::as_array_mut)
        .expect("read_apps garantiu a lista");
    let steam_index = apps.iter().position(|app| {
        app.get("name")
            .and_then(Value::as_str)
            .map(|name| {
                let name = name.to_lowercase();
                name.contains("steam") && name.contains("big picture")
            })
            .unwrap_or(false)
    });
    let command = overlay_command(exe);
    match steam_index {
        Some(index) => {
            if let Some(detached) = detached_mut(&mut apps[index]) {
                detached.push(Value::String(command));
            }
        }
        None => apps.push(json!({
            "name": "NexoPlay",
            "detached": [command],
        })),
    }
    write_apps(path, &root)?;
    Ok("Pronto: ao abrir o Steam Big Picture pelo Moonlight, \
        o NexoPlay sobe por cima. Se o Sunshine já estava aberto, \
        reinicie ele uma vez para valer."
        .to_string())
}

/// Desliga a integração: remove só o que o NexoPlay acrescentou.
pub fn disable(path: &Path) -> Result<String, String> {
    let mut root = read_apps(path)?;
    let removed = remove_our_entries(&mut root);
    if removed == 0 {
        return Ok("A integração já não estava no Sunshine; nada foi alterado.".to_string());
    }
    write_apps(path, &root)?;
    Ok("Integração removida do Sunshine. Reinicie ele uma vez para valer.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_apps(name: &str, content: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "nexoplay-sunshine-test-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("apps.json");
        std::fs::write(&path, content).unwrap();
        path
    }

    const ORIGINAL: &str = r#"{
  "env": { "PATH": "$(PATH):$(HOME)/.local/bin" },
  "apps": [
    { "name": "Desktop", "image-path": "desktop.png" },
    {
      "name": "Steam Big Picture",
      "detached": ["setsid steam steam://open/bigpicture"],
      "image-path": "steam.png"
    }
  ]
}"#;

    #[test]
    fn ligar_e_idempotente_e_faz_backup() {
        let path = temp_apps("ligar", ORIGINAL);
        let exe = Path::new("/usr/bin/nexoplay");
        enable(&path, exe).unwrap();
        enable(&path, exe).unwrap();
        let root: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let apps = root["apps"].as_array().unwrap();
        assert_eq!(apps.len(), 2);
        let detached = apps[1]["detached"].as_array().unwrap();
        assert_eq!(detached.len(), 2);
        assert_eq!(detached[0], "setsid steam steam://open/bigpicture");
        assert!(detached[1].as_str().unwrap().contains(MARKER));
        assert!(is_installed(&path));
        let backup = path.with_extension("json.nexoplay.bak");
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), ORIGINAL);
    }

    #[test]
    fn desligar_remove_so_o_nosso_trecho() {
        let path = temp_apps("desligar", ORIGINAL);
        enable(&path, Path::new("/usr/bin/nexoplay")).unwrap();
        disable(&path).unwrap();
        let root: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(root["env"]["PATH"], "$(PATH):$(HOME)/.local/bin");
        let apps = root["apps"].as_array().unwrap();
        assert_eq!(apps.len(), 2);
        assert_eq!(apps[0]["name"], "Desktop");
        assert_eq!(
            apps[1]["detached"].as_array().unwrap(),
            &vec![json!("setsid steam steam://open/bigpicture")]
        );
        assert!(!is_installed(&path));
        // Desligar de novo é inofensivo.
        disable(&path).unwrap();
    }

    #[test]
    fn sem_steam_big_picture_cria_app_nexoplay_e_remove_ao_desligar() {
        let path = temp_apps(
            "sem-steam",
            r#"{ "apps": [ { "name": "Desktop", "image-path": "desktop.png" } ] }"#,
        );
        enable(&path, Path::new("/usr/bin/nexoplay")).unwrap();
        let root: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let apps = root["apps"].as_array().unwrap();
        assert_eq!(apps.len(), 2);
        assert_eq!(apps[1]["name"], "NexoPlay");
        disable(&path).unwrap();
        let root: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(root["apps"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn json_invalido_e_ausente_dao_erro_sem_quebrar() {
        let path = temp_apps("invalido", "{ isso não é json");
        assert!(enable(&path, Path::new("/usr/bin/nexoplay")).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ isso não é json");
        assert!(!is_installed(&path));
        let missing = path.with_file_name("nao-existe.json");
        assert!(enable(&missing, Path::new("/usr/bin/nexoplay")).is_err());
        assert!(disable(&missing).is_err());
    }

    #[test]
    fn comando_reinicia_em_vez_de_travar_na_instancia_antiga() {
        let command = overlay_command(Path::new("/usr/bin/nexoplay"));
        assert!(command.contains(MARKER), "{command}");
        #[cfg(not(windows))]
        {
            assert!(command.contains("pkill -x nexoplay"), "{command}");
            assert!(!command.contains("pgrep"), "sem a guarda antiga: {command}");
            assert!(command.contains("exec '/usr/bin/nexoplay'"), "{command}");
        }
        #[cfg(windows)]
        assert!(command.contains("taskkill"), "{command}");
    }

    #[test]
    fn reconhece_a_entrada_manual_antiga() {
        let manual = ORIGINAL.replace(
            "\"setsid steam steam://open/bigpicture\"",
            "\"setsid steam steam://open/bigpicture\", \
             \"setsid sh -c \\\"sleep 4; pgrep -x nexoplay >/dev/null || exec /usr/bin/nexoplay\\\"\"",
        );
        let path = temp_apps("manual", &manual);
        assert!(is_installed(&path));
        disable(&path).unwrap();
        assert!(!is_installed(&path));
    }
}
