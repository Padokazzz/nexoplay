<div align="center">

<img src="src-tauri/icons/icon.png" alt="Logo do NexoPlay" width="160">

# NexoPlay

**Uma central de jogos estilo console para Linux, macOS e Windows.**

Navegue por Steam, Epic/GOG (Heroic), Ubisoft (Lutris), Hydra e suas ROMs
em uma interface única, simples e navegável só pelo controle —
sem precisar instalar os jogos para vê-los, e abrindo cada um pelo
lançador de origem. Jogos Steam abrem pela própria Steam, com Proton,
overlay e Steam Input intactos.

[![CI Tauri](https://github.com/Padokazzz/nexoplay/actions/workflows/tauri.yml/badge.svg)](https://github.com/Padokazzz/nexoplay/actions/workflows/tauri.yml)
[![Licença: MIT](https://img.shields.io/badge/licença-MIT-red.svg)](LICENSE)
[![Tauri 2](https://img.shields.io/badge/Tauri-2-24C8DB.svg)](https://tauri.app/)
[![Rust](https://img.shields.io/badge/Rust-núcleo-orange.svg)](https://www.rust-lang.org/)
[![Python 3.10+](https://img.shields.io/badge/python-3.10%2B-blue.svg)](https://www.python.org/)
[![Sem dependências](https://img.shields.io/badge/dependências-nenhuma-brightgreen.svg)](#por-que-ele-é-leve)

</div>

![Tela inicial do NexoPlay: destaque de mais jogados, acesso rápido e prateleiras Continuar jogando e Favoritos, com menu Biblioteca, Downloads, Contas e Ajustes](docs/images/home.svg)

![Biblioteca do NexoPlay filtrada: busca, chips de filtro combináveis, ordenação e grade de resultados](docs/images/biblioteca.svg)

> Imagens da interface com a biblioteca de demonstração, geradas por
> `scripts/make_readme_images.py` a partir das cores e da estrutura reais
> do app.


## Etapa 2: base Tauri multiplataforma

A v0.1.0 (Python, só biblioteca padrão) é a prova de conceito. A base
definitiva, já integrada à `main`, é
**Tauri**: interface web moderna e fluida com núcleo em Rust, leve o
bastante para PC modesto e multiplataforma de verdade — Nobara e
outras distros Linux, macOS e Windows, com caminhos e comandos de
cada fonte resolvidos por sistema operacional.

- `crates/nexoplay-core` — núcleo Rust: modelo, configuração por
  usuário, fontes (Steam, Heroic, Lutris, Hydra, ROMs) e lançador,
  com testes unitários e de integração.
- `src-tauri` — casca do app; expõe à interface os mesmos comandos
  da API da v0.1.0, e a interface só envia o `id` do jogo.
- `frontend` — a interface de console, com ponte que usa comandos
  Tauri no app e HTTP fora dele.
- CI compilando e testando em Linux, macOS e Windows
  (`.github/workflows/tauri.yml`).

A meta é a mesma: instalou, funciona — detecção automática das
fontes, entrada na Steam como jogo não-Steam e abertura pelo
controle, sem configurar nada na mão.

---

## Por que o NexoPlay existe

Quem joga no Linux como console — PC ligado na TV, controle na mão —
acaba pulando entre Steam, Heroic, Lutris, Hydra e pastas de ROM para
achar um jogo. O NexoPlay substitui essa **navegação**: uma home simples,
com áreas bem definidas, que mostra tudo o que você tem, instalado ou não.

Ele **não** substitui os lançadores. Ao apertar "Jogar", quem abre o jogo
é a Steam, o Heroic, o Lutris, o Hydra ou o emulador — cada um com suas
configurações, saves e compatibilidade já resolvidos.

## Recursos

- **Início estilo console** — destaque dinâmico, acesso rápido às seções,
  *Continuar jogando*, *Favoritos*, *Mais jogados* (somente instalados),
  *Instalados* e suas *Coleções*.
- **Biblioteca unificada** com busca, ordenação, filtros combináveis (loja,
  plataforma/console, instalados, favoritos, recentes e coleções) e
  coleções personalizadas do usuário.
- **Navegue sem instalar** — jogos não instalados aparecem na grade;
  quando a fonte permite, é possível baixar e acompanhar o progresso real
  na aba *Downloads*.
- **Controle de verdade** — direcional/analógico esquerdo com repetição ao
  segurar, `A` confirma, `B` volta, `Y` abre filtros, `LB/RB` troca de aba,
  `LT/RT` e analógico direito rolam listas longas e `Guide` (ou `Select+Start`)
  volta ao NexoPlay a qualquer momento. Teclado e mouse funcionam como reserva.
- **Contas e detecção automática** — fontes detectadas automaticamente em
  Linux (nativo, Flatpak, Snap), macOS e Windows, com estado de detecção
  visível na aba *Contas*. Nenhuma credencial fica no código.
- **Leve** — interface em HTML/CSS/JS puro com núcleo em Rust, animações
  apenas em `transform`/`opacity` e capas carregadas sob demanda.
- **Modo de demonstração** — sem nenhuma conta configurada, ele abre com
  uma biblioteca de exemplo rotulada, para testar a navegação na hora.
- **Atualização direto do GitHub** — verifica novas releases
  automaticamente ao abrir (configurável em *Ajustes*) ou manualmente,
  valida SHA-256 quando disponível e só baixa e instala após confirmação.

## Fontes suportadas

| Fonte | O que é lido | Como o jogo abre |
|---|---|---|
| **Steam** | Instalados dos arquivos locais; biblioteca completa opcional via API Web (SteamID + chave do próprio usuário) | `steam -applaunch <appid>` |
| **Heroic** (Epic/GOG/Amazon) | Biblioteca local em cache, incluindo não instalados | `heroic://launch` |
| **Lutris** (Ubisoft Connect e outros) | Banco SQLite local, somente leitura | `lutris:rungame/<slug>` |
| **Hydra** | Dados locais, de forma tolerante a formato* | `hydra --launch <id>` |
| **ROMs/ISOs** (EmuDeck) | Pastas por console (`ps2`, `gc`, `snes`...) | Emulador configurável por console |

\* O Hydra não publica uma API oficial para lançadores de terceiros.
A integração lê os dados locais dele; se o formato interno mudar, só essa
fonte pode precisar de ajuste — as demais não são afetadas.

## Instalação

### Pacote Linux (RPM/DEB, recomendado)

Baixe o instalador da sua distro na página de
[Releases](https://github.com/Padokazzz/nexoplay/releases) e instale:

```bash
sudo dnf install ./NexoPlay-*.rpm    # Nobara/Fedora
sudo apt install ./NexoPlay_*.deb     # Debian/Ubuntu
```

O pacote já configura a **permissão do controle**: ele instala a
regra udev `70-nexoplay-gamepad.rules`, que dá ao usuário da sessão
acesso de leitura a gamepads (sem abrir teclado/mouse), e a
pós-instalação recarrega as regras e reaplica nos dispositivos já
conectados. Instalou, o controle funciona — sem grupo, sem script.

Se você instalar de outro jeito (tarball, código-fonte, AppImage) e o
controle não responder, o equivalente manual é entrar no grupo
`input` e logar de novo:

```bash
sudo usermod -aG input "$USER"
```


Pré-requisito: **Python 3.10 ou mais novo** (já vem na maioria das
distribuições Linux).

### Pelo release (recomendado)

1. Baixe `nexoplay-<versão>.tar.gz` na página de
   [Releases](https://github.com/Padokazzz/nexoplay/releases).
2. Extraia e instale para o seu usuário (sem sudo):

```bash
tar -xzf nexoplay-*.tar.gz
cd nexoplay-*
./install.sh
```

3. Abra pelo menu de aplicativos ou rode:

```bash
nexoplay --kiosk
```

### Pelo código-fonte

```bash
git clone https://github.com/Padokazzz/nexoplay.git
cd nexoplay
./install.sh
```

### Executável único

O release também traz `nexoplay.pyz`, um único arquivo executável:

```bash
chmod +x nexoplay.pyz
./nexoplay.pyz --kiosk
```

### Dentro da Steam (modo console)

Para abrir a central pelo controle, direto do Big Picture:
**Jogos → Adicionar um jogo não-Steam** e aponte para
`~/.local/bin/nexoplay` com o argumento `--kiosk`.
A partir daí, o NexoPlay é a sua tela inicial — e os jogos Steam
continuam abrindo pela Steam.

## Primeiro uso

1. Abra o NexoPlay. Sem contas configuradas, ele mostra a biblioteca
   de **demonstração**.
2. Vá em **Contas** e confira cada fonte. Heroic, Lutris, Hydra e ROMs
   são detectados pelos dados locais, sem login.
3. Para ver a **biblioteca completa da Steam** (incluindo não instalados),
   informe seu SteamID e uma chave da
   [API Web da Steam](https://steamcommunity.com/dev/apikey) em Contas.
   Sem isso, só os instalados aparecem — o que já é suficiente para jogar.
4. Em **Ajustes**, aponte suas pastas de ROMs e os comandos de emulador
   por console, se fugirem do padrão do EmuDeck.
5. Clique em **Sincronizar todas as fontes**. Pronto.

A configuração fica em `~/.config/nexoplay/config.json` (permissão `600`).
A chave da Steam nunca é exibida de volta pela interface.

## Uso

```bash
nexoplay              # abre no navegador padrão
nexoplay --kiosk      # tela cheia, para TV/console
nexoplay --demo       # força a biblioteca de demonstração
nexoplay --no-browser # só o servidor local (testes, SSH)
nexoplay --port 9000  # porta local (padrão: 8971)
```

O servidor escuta **somente em `127.0.0.1`**. A interface envia apenas o
id do jogo ao abrir; o comando executado é montado no servidor a partir
dos dados locais da fonte — nenhum comando vindo da rede é executado.

## Por que ele é leve

- Zero dependências de runtime: só a biblioteca padrão do Python.
- Sem build de front-end: HTML, CSS e JavaScript puros, servidos localmente.
- Sem banco de dados próprio: lê os dados que os lançadores já mantêm.
- Roda bem em hardware modesto (testado em um i7-3770 com RX 580, e pensado
  para muito menos que isso).

## Arquitetura

```
src/nexoplay/
├── models.py      modelo único de jogo
├── config.py      configuração por usuário (lista branca, chave mascarada)
├── sources/       uma fonte por lançador, isoladas entre si
│   ├── steam.py   ├── heroic.py   ├── lutris.py
│   ├── hydra.py   └── roms.py
├── library.py     agrega as fontes, tolera falha individual
├── launcher.py    abre pelo id, comando montado no servidor
├── server.py      API local em 127.0.0.1
├── app.py         ponto de entrada (kiosk, demo, porta)
└── static/        interface de console (HTML/CSS/JS puros)
```

Cada fonte é um módulo independente com uma única função,
`discover(config) -> list[Game]`. Adicionar um lançador novo é escrever
um módulo desses e registrá-lo em `sources/__init__.py` — contribuições
são bem-vindas, veja [CONTRIBUTING.md](CONTRIBUTING.md).

## Desenvolvimento

```bash
git clone https://github.com/Padokazzz/nexoplay.git
cd nexoplay
python3 -m unittest discover -s tests -v
PYTHONPATH=src python3 -m nexoplay --demo
```

O fluxo é por branches curtas (`feat/...`, `fix/...`, `docs/...`) com
commits no padrão [Conventional Commits](https://www.conventionalcommits.org/pt-br/)
e merge para `main`. Releases são gerados por
`scripts/build_release.sh` e publicados pela workflow de release.

## Roadmap

- [x] Base Tauri multiplataforma com núcleo Rust (etapa 2)
- [x] CI em Linux, macOS e Windows
- [ ] Capas locais para ROMs e jogos sem arte
- [ ] Registro automático de jogos não-Steam na Steam
- [ ] Temas e grade configurável
- [ ] Novas fontes: GOG Galaxy (via Heroic), itch.io, Flatpak
- [ ] Pacotes `.deb`/`.rpm` e AUR

## Licença

[MIT](LICENSE) — use, modifique e distribua livremente.

---

<div align="center">
Feito para quem quer sentar no sofá, pegar o controle e só jogar.
</div>
