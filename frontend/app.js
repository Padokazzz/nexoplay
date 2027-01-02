"use strict";
/* NexoPlay — interface de console.
   Navegação por mouse, toque, teclado (setas/WASD, Enter, Esc, Q/E)
   e controle (Gamepad API: direcional, A, B, LB/RB). */

const state = {
  games: [],
  summary: null,
  config: null,
  filter: "all",
  search: "",
  section: "inicio",
  detailGame: null,
};

const $ = (selector) => document.querySelector(selector);

function toast(message) {
  const el = $("#toast");
  el.textContent = message;
  el.hidden = false;
  clearTimeout(toast.timer);
  toast.timer = setTimeout(() => { el.hidden = true; }, 3600);
}

/* api() vem de bridge.js: comandos Tauri no app, HTTP fora dele. */

/* Capa do jogo: URL remota (Steam/Heroic) direta, ou capa local
   de ROM pedida ao núcleo pelo id quando o card entra na tela
   (data URI, sem caminho de arquivo na interface). Sem capa, o
   card fica limpo, só com a inicial. */
const localCoverCache = new Map();
const coverObserver = ("IntersectionObserver" in window)
  ? new IntersectionObserver((entries) => {
      entries.forEach((entry) => {
        if (!entry.isIntersecting) return;
        coverObserver.unobserve(entry.target);
        loadLocalCover(entry.target);
      });
    }, { rootMargin: "400px" })
  : null;

async function loadLocalCover(coverEl) {
  const id = coverEl.dataset.coverId;
  if (!id) return;
  if (!localCoverCache.has(id)) {
    localCoverCache.set(id, api(`/api/cover?id=${encodeURIComponent(id)}`)
      .then((result) => (result && result.cover) || null)
      .catch(() => null));
  }
  const cover = await localCoverCache.get(id);
  if (cover) {
    const img = document.createElement("img");
    img.alt = "";
    img.src = cover;
    coverEl.textContent = "";
    coverEl.appendChild(img);
  }
}

function coverElement(game) {
  const cover = document.createElement("div");
  cover.className = "cover";
  cover.textContent = game.title.charAt(0);
  if (game.cover) {
    const img = document.createElement("img");
    img.alt = "";
    img.loading = "lazy";
    img.src = game.cover;
    img.addEventListener("error", () => img.remove());
    cover.textContent = "";
    cover.appendChild(img);
  } else if (game.has_local_cover) {
    cover.dataset.coverId = game.id;
    if (coverObserver) coverObserver.observe(cover);
    else loadLocalCover(cover);
  }
  return cover;
}

/* Card mínimo: capa grande, título e, discreto, a plataforma.
   Fonte, instalação e o resto ficam no detalhe. */
function gameCard(game) {
  const button = document.createElement("button");
  button.className = "game-card focusable" + (game.installed ? "" : " not-installed");
  button.appendChild(coverElement(game));
  const body = document.createElement("div");
  body.className = "card-body";
  const title = document.createElement("div");
  title.className = "card-title";
  title.textContent = game.title;
  body.appendChild(title);
  const platform = game.downloading ? "Baixando…" : (game.platform || game.source_label);
  if (platform) {
    const meta = document.createElement("div");
    meta.className = "card-meta";
    meta.textContent = platform;
    body.appendChild(meta);
  }
  button.appendChild(body);
  button.addEventListener("click", () => openDetail(game));
  return button;
}

/* A tela de início é a biblioteca: a grade é a tela principal. */
function renderHome() {
  renderLibrary();
}

function renderFilters() {
  const filters = $("#filters");
  filters.innerHTML = "";
  const options = [
    ["all", "Todos"],
    ["installed", "Instalados"],
    ...state.summary.sources.map((s) => [s.source, s.label.split(" ·")[0]]),
  ];
  options.forEach(([value, label]) => {
    const chip = document.createElement("button");
    chip.className = "chip focusable" + (state.filter === value ? " active" : "");
    chip.textContent = label;
    chip.addEventListener("click", () => {
      state.filter = value;
      renderLibrary();
    });
    filters.appendChild(chip);
  });
}

function renderLibrary() {
  renderFilters();
  const grid = $("#library-grid");
  grid.innerHTML = "";
  const term = state.search.trim().toLowerCase();
  const visible = state.games.filter((game) => {
    if (state.filter === "installed" && !game.installed) return false;
    if (!["all", "installed"].includes(state.filter) && game.source !== state.filter) return false;
    return !term || game.title.toLowerCase().includes(term);
  });
  visible.forEach((g) => grid.appendChild(gameCard(g)));
  $("#library-empty").hidden = visible.length > 0;
}

const ACCOUNT_INFO = [
  ["steam", "Steam", "Instalados vêm dos arquivos locais. Para navegar pela biblioteca completa sem instalar, informe seu SteamID e uma chave da API Web da Steam. Jogos abrem pela própria Steam."],
  ["heroic", "Heroic · Epic/GOG", "Lê a biblioteca local do Heroic, incluindo jogos não instalados."],
  ["lutris", "Lutris · Ubisoft e outros", "Lê o banco local do Lutris; sincronize a Ubisoft Connect dentro dele."],
  ["hydra", "Hydra", "Lê os dados locais do Hydra de forma tolerante (ele não tem API oficial)."],
  ["roms", "ROMs · EmuDeck", "Pastas de ROMs/ISOs por console, no padrão do EmuDeck. Configure em Ajustes."],
];

function renderAccounts() {
  const container = $("#accounts");
  container.innerHTML = "";
  ACCOUNT_INFO.forEach(([source, label, text]) => {
    const info = state.summary.sources.find((s) => s.source === source);
    const card = document.createElement("div");
    card.className = "account-card";
    let extra = "";
    if (source === "steam") {
      extra = `
        <label>SteamID (64 bits)
          <input id="steam-id" class="focusable" value="${state.config.steam_id || ""}" placeholder="7656119...">
        </label>
        <label>Chave da API Web da Steam
          <input id="steam-key" class="focusable" type="password" value="${state.config.steam_api_key || ""}" placeholder="opcional">
        </label>
        <button id="steam-save" class="primary focusable">Salvar e sincronizar</button>`;
    }
    card.innerHTML = `
      <h3>${label}</h3>
      <p>${text}</p>
      <p><strong>${info ? info.total : 0}</strong> jogos ·
         <strong>${info ? info.installed : 0}</strong> instalados</p>
      ${extra}`;
    container.appendChild(card);
  });
  const save = $("#steam-save");
  if (save) {
    save.addEventListener("click", async () => {
      await saveConfig({
        steam_id: $("#steam-id").value.trim(),
        steam_api_key: $("#steam-key").value.trim(),
      });
      toast("Conta Steam salva e biblioteca sincronizada.");
    });
  }
}

function renderSettings() {
  $("#rom-dirs").value = (state.config.rom_dirs || []).join("\n");
  $("#emulators").value = JSON.stringify(state.config.emulator_commands || {}, null, 2);
  $("#demo-mode").checked = Boolean(state.config.demo_mode);
  $("#show-steam-tools").checked = Boolean(state.config.show_steam_tools);
  $("#moonlight-overlay").checked = Boolean(state.config.moonlight_overlay);
}

function renderAll() {
  $("#demo-banner").hidden = !state.summary.demo;
  $("#library-count").textContent =
    `${state.summary.total} jogos · ${state.summary.installed} instalados`;
  renderHome();
  renderLibrary();
  renderAccounts();
  renderSettings();
}

async function loadAll() {
  const [data, config] = await Promise.all([api("/api/games"), api("/api/config")]);
  state.games = data.games;
  state.summary = data.summary;
  state.config = config;
  renderAll();
}

async function saveConfig(values) {
  const result = await api("/api/config", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(values),
  });
  await loadAll();
  return result;
}

function showSection(name) {
  if (name === "biblioteca") name = "inicio"; // início é a biblioteca
  state.section = name;
  document.querySelectorAll(".section").forEach((el) => {
    el.classList.toggle("active", el.id === `section-${name}`);
  });
  document.querySelectorAll(".menu-item").forEach((el) => {
    el.classList.toggle("active", el.dataset.section === name);
  });
}

function openDetail(game) {
  state.detailGame = game;
  const detailCover = $("#detail-cover");
  detailCover.innerHTML = "";
  detailCover.appendChild(coverElement(game));
  $("#detail-source").textContent = game.source_label;
  $("#detail-title").textContent = game.title;
  const hours = game.playtime_minutes
    ? ` · ${Math.round(game.playtime_minutes / 60)} h jogadas` : "";
  const estado = game.downloading
    ? "Baixando"
    : game.installed ? "Instalado" : "Não instalado";
  $("#detail-meta").textContent = `${game.platform || ""} · ${estado}${hours}`;
  const play = $("#detail-play");
  play.textContent = game.primary_label || (game.installed ? "Jogar" : "Abrir no lançador");
  play.disabled = game.primary_enabled === false;
  $("#detail").hidden = false;
  (play.disabled ? $("#detail-close") : play).focus();
}

function closeDetail() {
  $("#detail").hidden = true;
  state.detailGame = null;
}

async function playDetail() {
  if (!state.detailGame) return;
  const action = state.detailGame.primary_action || "play";
  if (action === "downloading" || action === "none") return;
  const path = action === "install" ? "/api/install" : "/api/launch";
  const result = await api(path, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ id: state.detailGame.id }),
  });
  toast(result.message);
  if (result.ok && action === "install") {
    // Download acontece na loja: sincroniza em seguida e de novo
    // depois, sem travar a navegação, para refletir o novo estado.
    closeDetail();
    syncSoon();
  } else if (result.ok) {
    closeDetail();
  }
}

/* Sincroniza sem bloquear: atualiza a grade e, se o detalhe do
   mesmo jogo estiver aberto, o estado dele. */
let syncTimer = null;
function syncSoon() {
  clearTimeout(syncTimer);
  syncTimer = setTimeout(async () => {
    try {
      await api("/api/refresh", { method: "POST" });
      await loadAll();
      if (state.detailGame) {
        const fresh = state.games.find((g) => g.id === state.detailGame.id);
        if (fresh) openDetail(fresh);
      }
    } catch {
      /* próxima sincronização manual resolve */
    }
  }, 4000);
}

/* Navegação espacial simples: setas movem o foco pelo elemento
   visível mais próximo na direção pedida. */
function focusables() {
  const root = $("#detail").hidden ? document : $("#detail");
  return [...root.querySelectorAll(".focusable, button, input, textarea")]
    .filter((el) => el.offsetParent !== null && !el.disabled);
}

function moveFocus(dx, dy) {
  const items = focusables();
  if (!items.length) return;
  const current = document.activeElement;
  if (!items.includes(current)) { items[0].focus(); return; }
  const rect = current.getBoundingClientRect();
  const cx = rect.left + rect.width / 2;
  const cy = rect.top + rect.height / 2;
  let best = null;
  let bestScore = Infinity;
  items.forEach((el) => {
    if (el === current) return;
    const r = el.getBoundingClientRect();
    const ex = r.left + r.width / 2 - cx;
    const ey = r.top + r.height / 2 - cy;
    if (dx && Math.sign(ex) !== dx) return;
    if (dy && Math.sign(ey) !== dy) return;
    const score = Math.abs(dx ? ex : ey) + Math.abs(dx ? ey : ex) * 2.5;
    if (score < bestScore) { bestScore = score; best = el; }
  });
  if (best) {
    best.focus();
    best.scrollIntoView({ block: "nearest", behavior: "smooth" });
  }
}

const SECTIONS = ["inicio", "contas", "ajustes"];
function cycleSection(step) {
  const index = SECTIONS.indexOf(state.section);
  showSection(SECTIONS[(index + step + SECTIONS.length) % SECTIONS.length]);
}

document.addEventListener("keydown", (event) => {
  const typing = ["INPUT", "TEXTAREA"].includes(document.activeElement.tagName);
  const key = event.key.toLowerCase();
  if (key === "escape") { closeDetail(); return; }
  if (typing) return;
  const moves = {
    arrowleft: [-1, 0], a: [-1, 0], arrowright: [1, 0], d: [1, 0],
    arrowup: [0, -1], w: [0, -1], arrowdown: [0, 1], s: [0, 1],
  };
  if (moves[key]) { event.preventDefault(); moveFocus(...moves[key]); }
  else if (key === "q") cycleSection(-1);
  else if (key === "e") cycleSection(1);
});

/* Controle: direcional move, A confirma, B volta, LB/RB troca de área.
   Fonte principal: leitura nativa no Rust (gilrs), que emite
   "gamepad-nav". A Gamepad API fica de reserva (navegador, ou se o
   nativo falhar); se as duas dispararem juntas, a duplicata da
   outra fonte dentro da janela é descartada. */
const NAV_ACTIONS = {
  left: () => moveFocus(-1, 0),
  right: () => moveFocus(1, 0),
  up: () => moveFocus(0, -1),
  down: () => moveFocus(0, 1),
  confirm: () => {
    const el = document.activeElement;
    if (el && el !== document.body) el.click();
    else ensureInitialFocus();
  },
  back: closeDetail,
  "prev-section": () => cycleSection(-1),
  "next-section": () => cycleSection(1),
};

let lastNav = { action: null, source: null, at: 0 };
function handleNavAction(action, source) {
  const run = NAV_ACTIONS[action];
  if (!run) return;
  const now = performance.now();
  if (lastNav.action === action && lastNav.source !== source
      && now - lastNav.at < 180) {
    return; // mesma ação vinda da outra fonte: é duplicata
  }
  lastNav = { action, source, at: now };
  run();
}

if (window.__TAURI__ && window.__TAURI__.event) {
  window.__TAURI__.event.listen("gamepad-nav", (event) => {
    handleNavAction(event.payload, "native");
  });
}

let padState = {};
setInterval(() => {
  const pad = navigator.getGamepads && [...navigator.getGamepads()].find(Boolean);
  if (!pad) return;
  const pressed = (i) => Boolean(pad.buttons[i] && pad.buttons[i].pressed);
  const edge = (name, down) => {
    if (down && !padState[name]) handleNavAction(name, "web");
    padState[name] = down;
  };
  edge("left", pressed(14) || pad.axes[0] < -0.6);
  edge("right", pressed(15) || pad.axes[0] > 0.6);
  edge("up", pressed(12) || pad.axes[1] < -0.6);
  edge("down", pressed(13) || pad.axes[1] > 0.6);
  edge("confirm", pressed(0));
  edge("back", pressed(1));
  edge("prev-section", pressed(4));
  edge("next-section", pressed(5));
}, 90);

document.querySelectorAll(".menu-item").forEach((item) => {
  item.addEventListener("click", () => showSection(item.dataset.section));
});
$("#search").addEventListener("input", (event) => {
  state.search = event.target.value;
  renderLibrary();
});
$("#detail-play").addEventListener("click", playDetail);
$("#detail-close").addEventListener("click", closeDetail);
$("#detail").addEventListener("click", (event) => {
  if (event.target.id === "detail") closeDetail();
});
$("#sync").addEventListener("click", async () => {
  await api("/api/refresh", { method: "POST" });
  await loadAll();
  toast("Fontes sincronizadas.");
});
$("#settings").addEventListener("submit", async (event) => {
  event.preventDefault();
  let emulators;
  try {
    emulators = JSON.parse($("#emulators").value);
  } catch {
    toast("JSON de emuladores inválido, nada foi salvo.");
    return;
  }
  const result = await saveConfig({
    rom_dirs: $("#rom-dirs").value.split("\n").map((s) => s.trim()).filter(Boolean),
    emulator_commands: emulators,
    demo_mode: $("#demo-mode").checked,
    show_steam_tools: $("#show-steam-tools").checked,
    moonlight_overlay: $("#moonlight-overlay").checked,
  });
  toast(
    (result && (result.moonlight_overlay_error || result.moonlight_overlay_message)) ||
      "Ajustes salvos."
  );
});

/* Foco inicial visível: o controle precisa de um ponto de partida
   assim que a biblioteca carrega, sem depender de clique/tecla. */
function ensureInitialFocus() {
  const items = focusables();
  if (!items.length) return;
  if (!items.includes(document.activeElement)) {
    const first = document.querySelector("#library-grid .game-card") || items[0];
    first.focus();
  }
}

loadAll().then(ensureInitialFocus);
