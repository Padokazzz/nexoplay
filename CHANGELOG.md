# Changelog

Todas as mudanças relevantes do NexoPlay são registradas aqui,
no formato [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/),
e as versões seguem [Versionamento Semântico](https://semver.org/lang/pt-BR/).

## [Não lançado]

### Adicionado

- Etapa 2 iniciada: base Tauri multiplataforma (Linux/Nobara e outras
  distros, macOS e Windows) na branch `feat/tauri-base` — núcleo Rust
  `nexoplay-core` com as cinco fontes portadas, casca Tauri com os
  mesmos comandos da API v0.1.0, interface com ponte Tauri/HTTP e CI
  nos três sistemas, com testes unitários e de integração.

## [0.1.0] - 2026-12-31

Primeira versão pública, para teste.

### Adicionado

- Central de jogos estilo console com home simples em três áreas:
  Continuar jogando, Suas fontes e Todos os jogos.
- Fontes Steam, Heroic (Epic/GOG/Amazon), Lutris (Ubisoft e outros),
  Hydra e ROMs/ISOs no padrão EmuDeck, todas lidas de dados locais.
- Navegação sem instalar: jogos não instalados aparecem na biblioteca;
  a abertura é delegada ao lançador de origem e jogos Steam abrem pela
  própria Steam.
- Biblioteca completa da Steam opcional via API Web, com SteamID e
  chave do próprio usuário, guardados só no arquivo local de configuração.
- Contas individuais por usuário, ajustes de pastas de ROMs e de
  comandos de emulador por console.
- Navegação completa por controle (Gamepad API), teclado, mouse e toque.
- Modo kiosk em tela cheia e modo de demonstração rotulado.
- Instalador sem sudo, atalho `.desktop`, executável único `.pyz`
  e tarball de release com somas SHA256.
