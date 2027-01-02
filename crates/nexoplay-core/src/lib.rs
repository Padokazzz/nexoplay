//! Núcleo do NexoPlay (etapa 2: base Tauri multiplataforma).
//!
//! Porte fiel da lógica Python da v0.1.0 para Rust, sem dependência de
//! interface: modelo de domínio, configuração por usuário com caminhos
//! resolvidos por sistema operacional (Linux, macOS e Windows), fontes
//! de jogos lidas dos dados locais e o lançador que delega a abertura
//! a cada loja (na Steam, `steam -applaunch`, preservando Proton,
//! overlay e Steam Input). O app Tauri em `src-tauri` é só a casca.

pub mod config;
pub mod covers;
pub mod demo;
pub mod gamepad;
pub mod launcher;
pub mod library;
pub mod models;
pub mod power;
pub mod session;
pub mod sources;
pub mod sunshine;
pub mod updater;
