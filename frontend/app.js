"use strict";
/* NexoPlay — interface de console.
   Navegação por mouse, toque, teclado (setas/WASD, Enter, Esc, Q/E,
   Home) e controle (direcional, A, B, LB/RB e Guide ou Select+Start
   para voltar ao NexoPlay, como o botão Home dos consoles). */

const state = {
  games: [],
  summary: null,
  config: null,
  filters: { source: null, platform: null, collection: null,
             installed: false, favorites: false, recent: false },
  search: "",
  mostPlayed: [],
  favorites: [],
  collections: {},
  section: "inicio",
  detailGame: null,
  recent: [],
  lastFocusedId: null,
  updateStatus: null,
  updateCheckedOnBoot: false,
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
function progressElement(activity, className) {
  const wrap = document.createElement("div");
  wrap.className = className || "progress";
  if (!activity || !["downloading", "preparing_shaders", "launching"].includes(activity.state)) {
    wrap.hidden = true;
    return wrap;
  }
  const track = document.createElement("div");
  track.className = "progress-track";
  const bar = document.createElement("div");
  bar.className = "progress-bar" + (activity.percent == null ? " indeterminate" : "");
  if (activity.percent != null) bar.style.width = `${activity.percent}%`;
  track.appendChild(bar);
  wrap.appendChild(track);
  return wrap;
}

function gameCard(game) {
  const button = document.createElement("button");
  button.dataset.gameId = game.id;
  button.className = "game-card focusable" + (game.installed ? "" : " not-installed");
  button.appendChild(coverElement(game));
  const body = document.createElement("div");
  body.className = "card-body";
  const title = document.createElement("div");
  title.className = "card-title";
  title.textContent = (game.favorite ? "★ " : "") + game.title;
  body.appendChild(title);
  const activity = game.activity;
  const active = activity && ["downloading", "preparing_shaders", "launching"].includes(activity.state);
  const platform = active
    ? activity.label
    : activity && activity.state === "error"
      ? activity.label
      : (game.platform || game.source_label);
  if (platform) {
    const meta = document.createElement("div");
    meta.className = "card-meta";
    meta.textContent = platform;
    body.appendChild(meta);
  }
  body.appendChild(progressElement(game.activity, "progress card-progress"));
  button.appendChild(body);
  button.addEventListener("click", () => openDetail(game));
  return button;
}

/* A tela de início é a biblioteca: a grade é a tela principal. */
function renderHome() {
  renderLibrary();
}

function activeFilterCount() {
  const f = state.filters;
  return [f.source, f.platform, f.collection, f.installed, f.favorites, f.recent]
    .filter(Boolean).length;
}
function clearFilters() {
  state.filters = { source: null, platform: null, collection: null,
                    installed: false, favorites: false, recent: false };
  state.search = "";
  $("#search").value = "";
  renderLibrary();
}
function renderFilters() {
  const filters = $("#filters");
  filters.innerHTML = "";
  const f = state.filters;
  const chip = (label, active, onClick) => {
    const el = document.createElement("button");
    el.className = "chip focusable" + (active ? " active" : "");
    el.textContent = label;
    el.addEventListener("click", () => { onClick(); renderLibrary(); });
    filters.appendChild(el);
    return el;
  };
  chip("★ Favoritos", f.favorites, () => { f.favorites = !f.favorites; });
  chip("Recentes", f.recent, () => { f.recent = !f.recent; });
  chip("Instalados", f.installed, () => { f.installed = !f.installed; });
  state.summary.sources.forEach((src) => {
    chip(src.label.split(" ·")[0], f.source === src.source, () => {
      f.source = f.source === src.source ? null : src.source;
    });
  });
  Object.keys(state.collections || {}).sort().forEach((name) => {
    chip(name, f.collection === name, () => {
      f.collection = f.collection === name ? null : name;
    });
  });
  const panel = chip(activeFilterCount()
    ? `Filtros (${activeFilterCount()}) · Y` : "Filtros · Y", false,
    () => openFilterPanel());
  panel.id = "open-filters";
}

function visibleGames() {
  const f = state.filters;
  const term = state.search.trim().toLowerCase();
  const collectionIds = f.collection ? (state.collections[f.collection] || []) : null;
  let visible = state.games.filter((game) => {
    if (f.installed && !game.installed) return false;
    if (f.favorites && !game.favorite) return false;
    if (f.recent && !state.recent.includes(game.id)) return false;
    if (f.source && game.source !== f.source) return false;
    if (f.platform && game.platform !== f.platform) return false;
    if (collectionIds && !collectionIds.includes(game.id)) return false;
    return !term || game.title.toLowerCase().includes(term);
  });
  if (f.recent) {
    visible.sort((a, b) => state.recent.indexOf(a.id) - state.recent.indexOf(b.id));
  }
  return visible;
}
function renderLibrary() {
  renderFilters();
  renderHeroAndShelves();
  const grid = $("#library-grid");
  grid.innerHTML = "";
  const visible = visibleGames();
  visible.forEach((g) => grid.appendChild(gameCard(g)));
  $("#library-empty").hidden = visible.length > 0;
  const title = $("#grid-title");
  if (title) title.textContent = activeFilterCount() || state.search
    ? `Resultados (${visible.length})` : "Todos os jogos";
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
    const detected = info && info.detected;
    const statusLabel = detected
      ? "Detectada automaticamente"
      : "Não encontrada neste dispositivo";
    card.innerHTML = `
      <span class="source-status ${detected ? "detected" : ""}">${statusLabel}</span>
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
  $("#show-launchers").checked = Boolean(state.config.show_launchers);
  $("#moonlight-overlay").checked = Boolean(state.config.moonlight_overlay);
  $("#auto-check-updates").checked = state.config.auto_check_updates !== false;
  $("#sort-order").value = state.config.sort_order || "name";
  renderUpdateUI();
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
  $("#loading").hidden = state.games.length > 0;
  const [data, config] = await Promise.all([api("/api/games"), api("/api/config")]);
  state.games = data.games;
  state.summary = data.summary;
  state.recent = data.recent || [];
  state.mostPlayed = data.most_played || [];
  state.favorites = data.favorites || [];
  state.collections = data.collections || {};
  state.config = config;
  $("#loading").hidden = true;
  renderAll();
  renderActivityBanner();
  maybePollActivity();
  if (!state.updateCheckedOnBoot) {
    state.updateCheckedOnBoot = true;
    if (state.config && state.config.auto_check_updates !== false) {
      checkUpdates(false);
    } else {
      refreshUpdateStatus();
    }
  }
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
  state.lastFocusedId = game.id;
  const detailCover = $("#detail-cover");
  detailCover.innerHTML = "";
  detailCover.appendChild(coverElement(game));
  $("#detail-source").textContent = game.source_label;
  $("#detail-title").textContent = game.title;
  const hours = game.playtime_minutes
    ? ` · ${Math.round(game.playtime_minutes / 60)} h jogadas` : "";
  const activity = game.activity || {};
  const estado = activity.label
    || (game.installed ? "Instalado" : "Não instalado");
  const size = game.size_label ? ` · ${game.size_label}` : "";
  $("#detail-meta").textContent = `${game.platform || ""} · ${estado}${size}${hours}`;
  $("#detail-extra").textContent = game.last_played
    ? `Última vez: ${new Date(game.last_played * 1000).toLocaleDateString("pt-BR")}`
    : "";
  renderDetailProgress(game);
  $("#detail-favorite").textContent = game.favorite ? "★ Favorito" : "Favoritar";
  $("#detail-uninstall").hidden = !game.can_uninstall;
  const play = $("#detail-play");
  play.textContent = game.primary_label || (game.installed ? "Jogar" : "Abrir no lançador");
  play.disabled = game.primary_enabled === false;
  $("#detail").hidden = false;
  (play.disabled ? $("#detail-close") : play).focus();
}

function renderDetailProgress(game) {
  const activity = game.activity || {};
  const active = ["downloading", "preparing_shaders", "launching"].includes(activity.state);
  const wrap = $("#detail-progress");
  wrap.hidden = !active && activity.state !== "error";
  $("#detail-progress-label").textContent = activity.label || "";
  const bar = $("#detail-progress-bar");
  bar.className = "progress-bar" + (activity.percent == null ? " indeterminate" : "");
  bar.style.width = activity.percent == null ? "" : `${activity.percent}%`;
}

function closeDetail() {
  $("#detail").hidden = true;
  state.detailGame = null;
  // Memória de foco: volta para o card de onde saiu.
  if (state.lastFocusedId) {
    const card = document.querySelector(
      `.game-card[data-game-id="${CSS.escape(state.lastFocusedId)}"]`);
    if (card) {
      card.focus();
      card.scrollIntoView({ block: "nearest", behavior: "smooth" });
    }
  }
}

async function playDetail() {
  if (!state.detailGame) return;
  const action = state.detailGame.primary_action || "play";
  if (action === "downloading" || action === "none") return;
  const path = action === "install" ? "/api/install" : "/api/launch";
  // Retorno visual imediato, antes mesmo da resposta.
  const game = state.detailGame;
  game.activity = action === "install"
    ? { state: "downloading", label: "Baixando…", percent: null, message: "" }
    : { state: "launching", label: `Abrindo ${game.title}…`, percent: null, message: "" };
  renderDetailProgress(game);
  renderActivityBanner();
  const result = await api(path, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ id: state.detailGame.id }),
  });
  toast(result.message);
  if (result.ok) {
    closeDetail();
    startActivityPolling();
  } else {
    game.activity = { state: "error", label: result.message, percent: null, message: result.message };
    renderDetailProgress(game);
    renderActivityBanner();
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

/* Navegação espacial previsível: setas/direcional movem o foco pelo
   elemento visível mais próximo na direção pedida, sem prender em seções
   e preservando transição limpa entre prateleiras, grade e menu lateral. */
function focusables() {
  const root = !$("#confirm").hidden
    ? $("#confirm")
    : !$("#update-modal").hidden
      ? $("#update-modal")
      : !$("#collection-panel").hidden
        ? $("#collection-panel")
        : !$("#filter-panel").hidden
          ? $("#filter-panel")
          : $("#detail").hidden ? document : $("#detail");
  return [...root.querySelectorAll(".focusable, button, input, textarea, select")]
    .filter((el) => el.offsetParent !== null && !el.disabled && !el.closest("[hidden]"));
}

function closestInDirection(current, candidates, dx, dy) {
  const rect = current.getBoundingClientRect();
  const cx = rect.left + rect.width / 2;
  const cy = rect.top + rect.height / 2;
  let best = null;
  let bestScore = Infinity;
  candidates.forEach((el) => {
    if (el === current) return;
    const r = el.getBoundingClientRect();
    const ex = r.left + r.width / 2 - cx;
    const ey = r.top + r.height / 2 - cy;
    if (dx && (Math.sign(ex) !== dx || Math.abs(ex) < 4)) return;
    if (dy && (Math.sign(ey) !== dy || Math.abs(ey) < 4)) return;
    const score = Math.abs(dx ? ex : ey) + Math.abs(dx ? ey : ex) * 2.5;
    if (score < bestScore) { bestScore = score; best = el; }
  });
  return best;
}

function moveFocus(dx, dy) {
  const items = focusables();
  if (!items.length) return;
  const current = document.activeElement;
  if (!items.includes(current)) { items[0].focus(); return; }

  const modalOpen = !$("#confirm").hidden || !$("#update-modal").hidden || !$("#collection-panel").hidden || !$("#filter-panel").hidden || !$("#detail").hidden;
  if (!modalOpen) {
    // Dentro de uma prateleira horizontal, prioriza irmãos da mesma linha.
    const row = current.closest(".game-row");
    if (row && dx !== 0) {
      const rowItems = items.filter((el) => el.closest(".game-row") === row);
      const nextInRow = closestInDirection(current, rowItems, dx, 0);
      if (nextInRow) {
        nextInRow.focus();
        nextInRow.scrollIntoView({ block: "nearest", inline: "nearest", behavior: "smooth" });
        return;
      }
      if (dx < 0) {
        const activeMenu = $(".menu-item.active") || $(".menu-item");
        if (activeMenu && items.includes(activeMenu)) {
          activeMenu.focus();
          return;
        }
      }
    }
    // Da barra lateral para o conteúdo principal: foca o destaque ou o item mais próximo.
    if (current.closest("#sidebar") && dx > 0) {
      const contentItems = items.filter((el) => el.closest("#content"));
      const hero = contentItems.find((el) => el.classList.contains("hero-card"));
      const target = hero || closestInDirection(current, contentItems, dx, 0) || contentItems[0];
      if (target) {
        target.focus();
        target.scrollIntoView({ block: "nearest", inline: "nearest", behavior: "smooth" });
        return;
      }
    }
  }

  let best = closestInDirection(current, items, dx, dy);
  // Se não há ninguém à esquerda no conteúdo, volta para o menu ativo da sidebar.
  if (!best && !modalOpen && dx < 0 && current.closest("#content")) {
    const activeMenu = $(".menu-item.active") || $(".menu-item");
    if (activeMenu && items.includes(activeMenu)) best = activeMenu;
  }
  if (best) {
    best.focus();
    best.scrollIntoView({ block: "nearest", inline: "nearest", behavior: "smooth" });
  }
}

function scrollList(direction) {
  const container = !$("#collection-panel").hidden
    ? $("#collection-panel .filter-card")
    : !$("#filter-panel").hidden
      ? $("#filter-panel .filter-card")
      : !$("#detail").hidden
        ? $("#detail .detail-card")
        : null;
  const step = direction * 360;
  if (container && container.scrollHeight > container.clientHeight) {
    container.scrollBy({ top: step, behavior: "smooth" });
    return;
  }
  window.scrollBy({ top: step, behavior: "smooth" });
  // Se o foco saiu da área visível após rolar, puxa para o item visível mais próximo.
  setTimeout(() => {
    const items = focusables().filter((el) => el.closest("#content"));
    if (!items.length) return;
    const current = document.activeElement;
    if (current && current.closest("#content")) {
      const r = current.getBoundingClientRect();
      if (r.bottom >= 0 && r.top <= window.innerHeight) return;
    }
    const visible = items.find((el) => {
      const r = el.getBoundingClientRect();
      return r.top >= 40 && r.bottom <= window.innerHeight;
    }) || items[0];
    if (visible) visible.focus({ preventScroll: true });
  }, 180);
}

const SECTIONS = ["inicio", "downloads", "contas", "ajustes"];
function cycleSection(step) {
  const index = SECTIONS.indexOf(state.section);
  showSection(SECTIONS[(index + step + SECTIONS.length) % SECTIONS.length]);
}

document.addEventListener("keydown", (event) => {
  const typing = ["INPUT", "TEXTAREA"].includes(document.activeElement.tagName);
  const key = event.key.toLowerCase();
  if (key === "escape") {
    if (!$("#confirm").hidden) closeConfirm();
    else if (!$("#update-modal").hidden) closeUpdateModal();
    else if (!$("#collection-panel").hidden) closeCollectionPanel();
    else if (!$("#filter-panel").hidden) closeFilterPanel();
    else closeDetail();
    return;
  }
  if (typing) return;
  const moves = {
    arrowleft: [-1, 0], a: [-1, 0], arrowright: [1, 0], d: [1, 0],
    arrowup: [0, -1], w: [0, -1], arrowdown: [0, 1], s: [0, 1],
  };
  if (key === "home") { event.preventDefault(); returnToLibrary(); }
  else if (moves[key]) { event.preventDefault(); moveFocus(...moves[key]); }
  else if (key === "q") cycleSection(-1);
  else if (key === "e") cycleSection(1);
  else if (key === "f") toggleFilterPanel();
});

/* Controle: direcional move, A confirma, B volta, LB/RB troca de área.
   Fonte principal: leitura nativa no Rust (gilrs), que emite
   "gamepad-nav". A Gamepad API fica de reserva (navegador, ou se o
   nativo falhar); se as duas dispararem juntas, a duplicata da
   outra fonte dentro da janela é descartada. */
/* Voltar ao NexoPlay (Guide/Home ou Select+Start, e ao fechar
   o jogo): biblioteca na frente, foco no card do jogo. */
function returnToLibrary(gameId) {
  if (!$("#confirm").hidden) closeConfirm();
  if (!$("#update-modal").hidden) $("#update-modal").hidden = true;
  if (!$("#collection-panel").hidden) $("#collection-panel").hidden = true;
  if (!$("#filter-panel").hidden) $("#filter-panel").hidden = true;
  $("#detail").hidden = true;
  state.detailGame = null;
  showSection("inicio");
  const id = gameId || state.lastFocusedId;
  if (id) state.lastFocusedId = id;
  const card = id && document.querySelector(
    `.game-card[data-game-id="${CSS.escape(id)}"]`);
  if (card) {
    card.focus();
    card.scrollIntoView({ block: "nearest", behavior: "smooth" });
  } else {
    ensureInitialFocus();
  }
}

const NAV_ACTIONS = {
  left: () => moveFocus(-1, 0),
  right: () => moveFocus(1, 0),
  up: () => moveFocus(0, -1),
  down: () => moveFocus(0, 1),
  confirm: () => {
    const el = document.activeElement;
    if (el && el.tagName === "SELECT" && el.options && el.options.length) {
      el.selectedIndex = (el.selectedIndex + 1) % el.options.length;
      el.dispatchEvent(new Event("change", { bubbles: true }));
      return;
    }
    if (el && el !== document.body) el.click();
    else ensureInitialFocus();
  },
  back: () => {
    if (!$("#confirm").hidden) closeConfirm();
    else if (!$("#update-modal").hidden) closeUpdateModal();
    else if (!$("#collection-panel").hidden) closeCollectionPanel();
    else if (!$("#filter-panel").hidden) closeFilterPanel();
    else closeDetail();
  },
  "prev-section": () => cycleSection(-1),
  "next-section": () => cycleSection(1),
  "scroll-up": () => scrollList(-1),
  "scroll-down": () => scrollList(1),
  home: () => returnToLibrary(),
  filters: () => toggleFilterPanel(),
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

/* Indicador discreto de controle: aparece quando nenhuma
   fonte enxerga gamepad e some sozinho quando ele aparece
   (o virtual do Moonlight pode conectar depois da abertura). */
let nativePadConnected = null;
let webPadConnected = false;
function renderPadStatus() {
  const el = $("#gamepad-status");
  if (!el) return;
  el.hidden = !(nativePadConnected === false && !webPadConnected);
}

if (window.__TAURI__ && window.__TAURI__.event) {
  window.__TAURI__.event.listen("gamepad-nav", (event) => {
    handleNavAction(event.payload, "native");
  });
  window.__TAURI__.event.listen("gamepad-status", (event) => {
    nativePadConnected = Boolean(event.payload);
    renderPadStatus();
  });
  // O jogo fechou: a casca já trouxe a janela para a frente;
  // aqui sincroniza e devolve o foco ao card dele.
  window.__TAURI__.event.listen("game-returned", async (event) => {
    const id = event.payload && event.payload.id;
    try { await loadAll(); } catch { /* grade atual continua */ }
    returnToLibrary(id);
    if (event.payload && event.payload.title) {
      toast(`Voltou ao NexoPlay.`);
    }
  });
}

const webPadRepeater = createPadRepeater();
setInterval(() => {
  const pad = navigator.getGamepads && [...navigator.getGamepads()].find(Boolean);
  if (Boolean(pad) !== webPadConnected) {
    webPadConnected = Boolean(pad);
    if (!webPadConnected) webPadRepeater.reset();
    renderPadStatus();
  }
  if (!pad) return;
  const now = performance.now();
  const fire = (name) => handleNavAction(name, "web");
  const pressed = (i) => Boolean(pad.buttons[i] && pad.buttons[i].pressed);
  const triggerDown = (i) => Boolean(pad.buttons[i] && (pad.buttons[i].pressed || pad.buttons[i].value > 0.5));
  const axis = (i) => (typeof pad.axes[i] === "number" ? pad.axes[i] : 0);

  webPadRepeater.update("left", pressed(14) || axis(0) < -PAD_DEADZONE, now, fire, true);
  webPadRepeater.update("right", pressed(15) || axis(0) > PAD_DEADZONE, now, fire, true);
  webPadRepeater.update("up", pressed(12) || axis(1) < -PAD_DEADZONE, now, fire, true);
  webPadRepeater.update("down", pressed(13) || axis(1) > PAD_DEADZONE, now, fire, true);
  webPadRepeater.update("scroll-up", triggerDown(6) || axis(3) < -PAD_DEADZONE, now, fire, true);
  webPadRepeater.update("scroll-down", triggerDown(7) || axis(3) > PAD_DEADZONE, now, fire, true);

  webPadRepeater.update("confirm", pressed(0), now, fire, false);
  webPadRepeater.update("back", pressed(1), now, fire, false);
  webPadRepeater.update("prev-section", pressed(4), now, fire, false);
  webPadRepeater.update("next-section", pressed(5), now, fire, false);
  webPadRepeater.update("filters", pressed(3), now, fire, false);
  webPadRepeater.update("home", pressed(16) || (pressed(8) && pressed(9)), now, fire, false);
}, 50);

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
    show_launchers: $("#show-launchers").checked,
    moonlight_overlay: $("#moonlight-overlay").checked,
    auto_check_updates: $("#auto-check-updates").checked,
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
    const first = document.querySelector(".hero-card") || document.querySelector("#library-grid .game-card") || items[0];
    first.focus();
  }
}

document.addEventListener("focusin", (event) => {
  const card = event.target.closest && event.target.closest(".game-card[data-game-id]");
  const backdrop = $("#backdrop");
  if (!card || !backdrop) return;
  const game = state.games.find((g) => g.id === card.dataset.gameId);
  // Hero dinâmico: acompanha o jogo focado, com respiro para
  // não trocar a cada passo rápido do direcional.
  if (game && !card.classList.contains("hero-card")) {
    clearTimeout(renderHero.timer);
    renderHero.timer = setTimeout(() => renderHero(game), 260);
  }
  if (game && game.cover) {
    backdrop.style.backgroundImage = `url("${game.cover}")`;
    backdrop.classList.add("visible");
  } else {
    backdrop.classList.remove("visible");
  }
});

loadAll().then(ensureInitialFocus);

/* Atividade e downloads: indicador discreto na home, aba
   Downloads e acompanhamento periódico leve enquanto houver
   algo acontecendo. Para sozinho quando nada estiver ativo. */
const ACTIVE_STATES = ["downloading", "preparing_shaders", "launching"];
const isActive = (game) => game.activity && ACTIVE_STATES.includes(game.activity.state);

function renderActivityBanner() {
  const banner = $("#activity-banner");
  const active = state.games.filter(isActive);
  const errors = state.games.filter((g) => g.activity && g.activity.state === "error");
  const shown = [...active, ...errors];
  banner.hidden = shown.length === 0;
  banner.innerHTML = "";
  shown.slice(0, 3).forEach((game) => {
    const row = document.createElement("div");
    row.className = "activity-row";
    const name = document.createElement("span");
    name.className = "activity-name";
    name.textContent = game.title;
    const label = document.createElement("span");
    label.className = "activity-label";
    label.textContent = game.activity.label;
    row.append(name, label);
    if (isActive(game)) row.appendChild(progressElement(game.activity, "progress"));
    banner.appendChild(row);
  });
  renderDownloads();
}

function renderDownloads() {
  const list = $("#downloads-list");
  if (!list) return;
  const relevant = state.games.filter((g) =>
    isActive(g) || (g.activity && g.activity.state === "error")
    || state.recent.includes(g.id));
  const ordered = [...relevant].sort((a, b) =>
    (isActive(b) - isActive(a)) || a.title.localeCompare(b.title));
  list.innerHTML = "";
  ordered.forEach((game) => {
    const row = document.createElement("div");
    row.className = "download-row";
    row.appendChild(coverElement(game));
    const body = document.createElement("div");
    body.className = "download-body";
    const title = document.createElement("div");
    title.className = "card-title";
    title.textContent = game.title;
    const meta = document.createElement("div");
    meta.className = "card-meta";
    const label = (game.activity && game.activity.label)
      || (game.installed ? "Instalado" : "Não instalado");
    meta.textContent = [label, game.size_label].filter(Boolean).join(" · ");
    body.append(title, meta, progressElement(game.activity, "progress"));
    row.appendChild(body);
    list.appendChild(row);
  });
  $("#downloads-empty").hidden = ordered.length > 0;
}

let activityTimer = null;
let wasActive = false;
function maybePollActivity() {
  if (state.games.some(isActive)) startActivityPolling();
}
function startActivityPolling() {
  if (activityTimer) return;
  const tick = async () => {
    try {
      const data = await api("/api/activity");
      const byId = new Map((data.activities || []).map((a) => [a.id, a]));
      state.games.forEach((game) => {
        const fresh = byId.get(game.id);
        if (!fresh) return;
        game.activity = fresh.activity;
        game.installed = fresh.installed;
        game.downloading = fresh.downloading;
        game.primary_action = fresh.primary_action;
        game.primary_label = fresh.primary_label;
        game.primary_enabled = fresh.primary_enabled;
        game.can_uninstall = fresh.can_uninstall;
        if (fresh.size_label) game.size_label = fresh.size_label;
      });
      updateCardsInPlace();
      renderActivityBanner();
      if (state.detailGame) {
        const fresh = state.games.find((g) => g.id === state.detailGame.id);
        if (fresh) renderDetailProgress(fresh);
      }
      if (data.active) {
        wasActive = true;
        activityTimer = setTimeout(tick, 2000);
      } else {
        activityTimer = null;
        if (wasActive) {
          wasActive = false;
          const focusedId = state.lastFocusedId;
          await loadAll();
          if (focusedId) {
            const card = document.querySelector(
              `.game-card[data-game-id="${CSS.escape(focusedId)}"]`);
            if (card && $("#detail").hidden) card.focus();
          }
        }
      }
    } catch {
      activityTimer = setTimeout(tick, 4000);
    }
  };
  activityTimer = setTimeout(tick, 1200);
}

/* Atualiza progresso dos cards sem reconstruir a grade:
   foco e rolagem ficam onde estavam, mesmo com 458 ROMs. */
function updateCardsInPlace() {
  document.querySelectorAll(".game-card[data-game-id]").forEach((card) => {
    const game = state.games.find((g) => g.id === card.dataset.gameId);
    if (!game) return;
    card.classList.toggle("not-installed", !game.installed);
    const meta = card.querySelector(".card-meta");
    if (meta && isActive(game)) meta.textContent = game.activity.label;
    const old = card.querySelector(".card-progress");
    if (old) old.replaceWith(progressElement(game.activity, "progress card-progress"));
  });
}

/* Favoritar e apagar, sempre com confirmação clara para apagar. */
$("#detail-favorite").addEventListener("click", async () => {
  if (!state.detailGame) return;
  const result = await api("/api/favorite", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ id: state.detailGame.id }),
  });
  state.detailGame.favorite = Boolean(result.favorite);
  $("#detail-favorite").textContent = result.favorite ? "★ Favorito" : "Favoritar";
  toast(result.favorite ? "Adicionado aos favoritos." : "Removido dos favoritos.");
});

let confirmAction = null;
function askConfirm(title, text, action) {
  $("#confirm-title").textContent = title;
  $("#confirm-text").textContent = text;
  confirmAction = action;
  $("#confirm").hidden = false;
  $("#confirm-no").focus(); // seguro por padrão: foco no Cancelar
}
function closeConfirm() {
  $("#confirm").hidden = true;
  confirmAction = null;
  const back = $("#detail-uninstall");
  if (back && !$("#detail").hidden) back.focus();
}
$("#confirm-no").addEventListener("click", closeConfirm);
$("#confirm-yes").addEventListener("click", async () => {
  const action = confirmAction;
  closeConfirm();
  if (action) await action();
});

$("#detail-uninstall").addEventListener("click", () => {
  const game = state.detailGame;
  if (!game) return;
  const size = game.size_label ? ` Libera ${game.size_label}.` : "";
  const text = game.source === "roms"
    ? `Apagar o arquivo de "${game.title}" do disco?${size} Não dá para desfazer.`
    : `Desinstalar "${game.title}"?${size} Você pode baixar de novo depois.`;
  askConfirm("Apagar jogo?", text, async () => {
    const result = await api("/api/uninstall", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ id: game.id, confirmed: true }),
    });
    toast(result.message);
    if (result.ok) {
      closeDetail();
      await loadAll();
      startActivityPolling();
    }
  });
});

$("#sort-order").addEventListener("change", async (event) => {
  await saveConfig({ sort_order: event.target.value });
  $("#sort-order").focus();
});

$("#clear-filters").addEventListener("click", () => {
  clearFilters();
  ensureInitialFocus();
});

/* Home rica e leve: hero dos mais jogados + prateleiras.
   Só composição, cor e escala; um único fundo desfocado
   reaproveitado, capas preguiçosas, nada de blur em card. */
function gamesByIds(ids) {
  return ids.map((id) => state.games.find((g) => g.id === id)).filter(Boolean);
}
function heroGame() {
  return gamesByIds(state.mostPlayed)[0]
    || gamesByIds(state.recent)[0]
    || state.games.find((g) => g.installed)
    || state.games[0];
}
function renderHero(game) {
  const hero = $("#hero");
  if (!game || activeFilterCount() || state.search) { hero.hidden = true; return; }
  hero.hidden = false;
  hero.innerHTML = "";
  const card = document.createElement("button");
  card.className = "hero-card focusable";
  card.dataset.gameId = game.id;
  const bg = document.createElement("div");
  bg.className = "hero-bg";
  if (game.cover) bg.style.backgroundImage = `url("${game.cover}")`;
  const body = document.createElement("div");
  body.className = "hero-body";
  const kicker = document.createElement("div");
  kicker.className = "hero-kicker";
  kicker.textContent = state.mostPlayed.includes(game.id)
    ? "Mais jogados" : "Destaque";
  const title = document.createElement("div");
  title.className = "hero-title";
  title.textContent = game.title;
  const meta = document.createElement("div");
  meta.className = "hero-meta";
  const hours = game.playtime_minutes
    ? `${Math.round(game.playtime_minutes / 60)} h jogadas` : null;
  const estado = (game.activity && game.activity.label)
    || (game.installed ? "Instalado" : "Não instalado");
  meta.textContent = [game.source_label, game.platform, hours, estado]
    .filter(Boolean).join(" · ");
  const cta = document.createElement("div");
  cta.className = "hero-cta";
  cta.textContent = game.primary_label || "Jogar";
  body.append(kicker, title, meta, progressElement(game.activity, "progress"), cta);
  card.append(bg, body);
  card.addEventListener("click", () => openDetail(game));
  hero.appendChild(card);
}
function shelf(title, games, onMore) {
  if (!games.length) return null;
  const wrap = document.createElement("div");
  wrap.className = "shelf";
  const head = document.createElement("div");
  head.className = "shelf-head";
  const h = document.createElement("h2");
  h.className = "area-title";
  h.textContent = title;
  head.appendChild(h);
  if (onMore) {
    const more = document.createElement("button");
    more.className = "chip focusable";
    more.textContent = "Ver todos";
    more.addEventListener("click", onMore);
    head.appendChild(more);
  }
  const row = document.createElement("div");
  row.className = "game-row";
  games.slice(0, 12).forEach((g) => row.appendChild(gameCard(g)));
  wrap.append(head, row);
  return wrap;
}
function renderQuickAccess() {
  const wrap = $("#quick-access");
  if (!wrap) return;
  const filtering = activeFilterCount() > 0 || Boolean(state.search);
  wrap.hidden = filtering;
  wrap.innerHTML = "";
  if (filtering) return;
  const btn = (label, onClick) => {
    const el = document.createElement("button");
    el.className = "chip focusable";
    el.textContent = label;
    el.addEventListener("click", onClick);
    wrap.appendChild(el);
  };
  btn("Biblioteca completa", () => {
    const gridCard = document.querySelector("#library-grid .game-card");
    if (gridCard) {
      gridCard.focus();
      gridCard.scrollIntoView({ block: "nearest", behavior: "smooth" });
    }
  });
  btn("Downloads", () => { showSection("downloads"); ensureInitialFocus(); });
  btn("Contas", () => { showSection("contas"); ensureInitialFocus(); });
  btn("Ajustes", () => { showSection("ajustes"); ensureInitialFocus(); });
  btn("Filtros · Y", () => openFilterPanel());
}

function renderHeroAndShelves() {
  const filtering = activeFilterCount() > 0 || Boolean(state.search);
  renderHero(heroGame());
  renderQuickAccess();
  const shelves = $("#shelves");
  shelves.innerHTML = "";
  if (filtering) return;
  const favs = state.games.filter((g) => g.favorite);
  const parts = [
    shelf("Continuar jogando", gamesByIds(state.recent)),
    shelf("★ Favoritos", favs, () => {
      state.filters.favorites = true; renderLibrary(); ensureInitialFocus();
    }),
    shelf("Mais jogados", gamesByIds(state.mostPlayed)),
    shelf("Instalados", state.games.filter((g) => g.installed), () => {
      state.filters.installed = true; renderLibrary(); ensureInitialFocus();
    }),
  ];
  Object.keys(state.collections || {}).sort().forEach((name) => {
    const colGames = gamesByIds(state.collections[name] || []);
    if (colGames.length) {
      parts.push(shelf(`Coleção · ${name}`, colGames, () => {
        state.filters.collection = name; renderLibrary(); ensureInitialFocus();
      }));
    }
  });
  parts.forEach((part) => { if (part) shelves.appendChild(part); });
}

/* Modal de coleções no detalhe do jogo: adicionar/remover ou criar nova. */
function openCollectionPanel() {
  if (!state.detailGame) return;
  $("#collection-game-title").textContent = state.detailGame.title;
  $("#collection-new-name").value = "";
  renderCollectionPanel();
  $("#collection-panel").hidden = false;
  const first = $("#collection-list .chip") || $("#collection-new-name");
  if (first) first.focus();
}
function closeCollectionPanel() {
  $("#collection-panel").hidden = true;
  if (!$("#detail").hidden) $("#detail-collections").focus();
}
function renderCollectionPanel() {
  const list = $("#collection-list");
  list.innerHTML = "";
  const game = state.detailGame;
  if (!game) return;
  const names = Object.keys(state.collections || {}).sort();
  if (!names.length) {
    const empty = document.createElement("span");
    empty.className = "muted";
    empty.textContent = "Nenhuma coleção criada ainda.";
    list.appendChild(empty);
    return;
  }
  names.forEach((name) => {
    const ids = state.collections[name] || [];
    const inCollection = ids.includes(game.id);
    const chip = document.createElement("button");
    chip.className = "chip focusable" + (inCollection ? " active" : "");
    chip.textContent = (inCollection ? "✓ " : "+ ") + name;
    chip.addEventListener("click", async () => {
      const res = await api("/api/collections/toggle", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ name, id: game.id }),
      });
      if (res && res.ok) {
        await loadAll();
        state.detailGame = state.games.find((g) => g.id === game.id) || game;
        renderCollectionPanel();
        toast(res.added ? `Adicionado a "${name}".` : `Removido de "${name}".`);
      } else {
        toast((res && res.message) || "Não foi possível atualizar a coleção.");
      }
    });
    list.appendChild(chip);
  });
}
$("#detail-collections").addEventListener("click", openCollectionPanel);
$("#collection-close").addEventListener("click", closeCollectionPanel);
$("#collection-panel").addEventListener("click", (event) => {
  if (event.target.id === "collection-panel") closeCollectionPanel();
});
$("#collection-create-btn").addEventListener("click", async () => {
  if (!state.detailGame) return;
  const raw = $("#collection-new-name").value.trim();
  if (!raw) { toast("Digite um nome para a coleção."); return; }
  const created = await api("/api/collections/create", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ name: raw }),
  });
  if (!created || !created.ok) {
    toast((created && created.message) || "Não foi possível criar a coleção.");
    return;
  }
  const toggled = await api("/api/collections/toggle", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ name: created.name, id: state.detailGame.id }),
  });
  await loadAll();
  state.detailGame = state.games.find((g) => g.id === state.detailGame.id) || state.detailGame;
  $("#collection-new-name").value = "";
  renderCollectionPanel();
  if (toggled && toggled.ok) toast(`Adicionado a "${created.name}".`);
});

/* Painel de filtros (botão Y): fonte/loja, plataforma,
   instalados, favoritos, recentes e ordenação, sem sair
   da biblioteca. Aplica na hora; B/Esc volta com foco na grade. */
let filterDraft = null;
function toggleFilterPanel() {
  if (!$("#filter-panel").hidden) closeFilterPanel();
  else openFilterPanel();
}
function openFilterPanel() {
  if (state.section !== "inicio") showSection("inicio");
  filterDraft = { ...state.filters };
  renderFilterPanel();
  $("#filter-panel").hidden = false;
  const first = $("#filter-panel .chip.active") || $("#filter-panel .focusable");
  if (first) first.focus();
}
function closeFilterPanel() {
  $("#filter-panel").hidden = true;
  filterDraft = null;
  const card = state.lastFocusedId && document.querySelector(
    `#library-grid .game-card[data-game-id="${CSS.escape(state.lastFocusedId)}"]`);
  (card || $("#open-filters") || document.querySelector("#library-grid .game-card"))
    ?.focus();
}
function renderFilterPanel() {
  const groups = $("#filter-groups");
  groups.innerHTML = "";
  const group = (title, options, current, pick) => {
    const wrap = document.createElement("div");
    wrap.className = "filter-group";
    const h = document.createElement("h3");
    h.textContent = title;
    const row = document.createElement("div");
    row.className = "filters";
    options.forEach(([value, label]) => {
      const chip = document.createElement("button");
      chip.className = "chip focusable" + (current === value ? " active" : "");
      chip.textContent = label;
      chip.addEventListener("click", () => {
        pick(value);
        state.filters = { ...filterDraft };
        renderLibrary();
        renderFilterPanel();
        const fresh = [...$("#filter-groups").querySelectorAll(".chip")]
          .find((c) => c.textContent === label && c.classList.contains("active"));
        if (fresh) fresh.focus();
      });
      row.appendChild(chip);
    });
    wrap.append(h, row);
    groups.appendChild(wrap);
  };
  group("Loja / fonte",
    [[null, "Todas"], ...state.summary.sources.map((s) => [s.source, s.label.split(" ·")[0]])],
    filterDraft.source, (v) => { filterDraft.source = v; });
  const platforms = [...new Set(state.games.map((g) => g.platform).filter(Boolean))].sort();
  if (platforms.length) {
    group("Plataforma / console",
      [[null, "Todas"], ...platforms.map((p) => [p, p])],
      filterDraft.platform, (v) => { filterDraft.platform = v; });
  }
  group("Mostrar",
    [[false, "Todos"], [true, "Só instalados"]],
    filterDraft.installed, (v) => { filterDraft.installed = v; });
  group("Favoritos",
    [[false, "Todos"], [true, "Só favoritos"]],
    filterDraft.favorites, (v) => { filterDraft.favorites = v; });
  group("Recentes",
    [[false, "Todos"], [true, "Só recentes"]],
    filterDraft.recent, (v) => { filterDraft.recent = v; });
  const collectionNames = Object.keys(state.collections || {}).sort();
  if (collectionNames.length) {
    group("Coleções",
      [[null, "Todas"], ...collectionNames.map((name) => [name, name])],
      filterDraft.collection, (v) => { filterDraft.collection = v; });
  }
  group("Ordenação",
    [["name", "Nome"], ["recent", "Recentes"], ["installed_first", "Instalados primeiro"]],
    state.config.sort_order || "name",
    async (v) => { await saveConfig({ sort_order: v }); openFilterPanel(); });
}
$("#filter-apply").addEventListener("click", closeFilterPanel);
$("#filter-clear").addEventListener("click", () => {
  clearFilters();
  filterDraft = { ...state.filters };
  renderFilterPanel();
  $("#filter-clear").focus();
});
$("#filter-close").addEventListener("click", closeFilterPanel);
$("#filter-panel").addEventListener("click", (event) => {
  if (event.target.id === "filter-panel") closeFilterPanel();
});

/* Relógio discreto da lateral, como nos consoles. */
function renderClock() {
  const el = $("#clock");
  if (el) {
    el.textContent = new Date().toLocaleTimeString("pt-BR",
      { hour: "2-digit", minute: "2-digit" });
  }
}
renderClock();
setInterval(renderClock, 30000);

/* Atualização do próprio app direto do GitHub:
   aviso discreto sem roubar foco, modal com confirmação segura e
   progresso real quando informado. */
let updatePollTimer = null;
let updateReturnFocus = null;

async function refreshUpdateStatus() {
  try {
    state.updateStatus = await api("/api/update/status");
    renderUpdateUI();
  } catch { /* fora do Tauri sem endpoint */ }
}

async function checkUpdates(manual) {
  if (manual) {
    $("#update-settings-status").textContent = "Verificando atualizações…";
  }
  try {
    const status = await api("/api/update/check", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ manual: Boolean(manual) }),
    });
    state.updateStatus = status;
    renderUpdateUI();
    if (manual && status && status.message) toast(status.message);
  } catch {
    if (manual) {
      $("#update-settings-status").textContent =
        "Não foi possível verificar atualizações agora.";
      toast("Não foi possível verificar atualizações agora.");
    }
  }
}

function renderUpdateUI() {
  const st = state.updateStatus;
  const banner = $("#update-banner");
  const versions = $("#update-versions");
  const statusEl = $("#update-settings-status");
  const openBtn = $("#open-update-modal-btn");
  if (!st) return;

  if (versions) {
    versions.textContent = st.latest_version
      ? `Versão atual: ${st.current_version} · Disponível: ${st.latest_version}`
      : `Versão atual: ${st.current_version}`;
  }
  if (statusEl) statusEl.textContent = st.message || "";
  if (openBtn) openBtn.hidden = st.state !== "available";

  if (banner) {
    const showBanner = st.state === "available";
    banner.hidden = !showBanner;
    if (showBanner) {
      $("#update-banner-text").textContent =
        `Nova versão do NexoPlay disponível: ${st.latest_version}`;
    }
  }
  if (!$("#update-modal").hidden) renderUpdateModal();
}

function openUpdateModal() {
  updateReturnFocus = document.activeElement;
  renderUpdateModal();
  $("#update-modal").hidden = false;
  // Foco inicial sempre na opção segura (Cancelar/Voltar).
  $("#update-cancel").focus();
}

function closeUpdateModal() {
  $("#update-modal").hidden = true;
  if (updateReturnFocus && updateReturnFocus.offsetParent !== null) {
    updateReturnFocus.focus();
  }
}

function renderUpdateModal() {
  const st = state.updateStatus;
  if (!st) return;
  $("#update-modal-versions").textContent = st.latest_version
    ? `Versão atual: ${st.current_version} → Nova versão: ${st.latest_version}`
    : `Versão atual: ${st.current_version}`;
  const notes = $("#update-modal-notes");
  notes.textContent = st.notes_summary || "Sem notas nesta release.";
  notes.hidden = !st.notes_summary;

  const active = ["downloading", "verifying", "installing"].includes(st.state);
  const progress = $("#update-modal-progress");
  progress.hidden = !active;
  if (active) {
    const pctText = st.percent != null ? ` (${st.percent}%)` : "";
    $("#update-modal-progress-label").textContent = `${st.message}${pctText}`;
    const bar = $("#update-modal-progress-bar");
    bar.className = "progress-bar" + (st.percent == null ? " indeterminate" : "");
    bar.style.width = st.percent == null ? "" : `${st.percent}%`;
  }

  const hint = $("#update-modal-hint");
  hint.hidden = !st.message || active;
  hint.textContent = st.message || "";

  const canInstall = st.state === "available" && st.has_compatible_asset;
  const noAsset = st.state === "available" && !st.has_compatible_asset;
  const installed = st.state === "installed";

  $("#update-confirm").hidden = !canInstall;
  $("#update-release-page").hidden = !noAsset;
  $("#update-restart").hidden = !installed;
  $("#update-cancel").textContent = installed ? "Depois" : "Cancelar";
}

function pollUpdateStatus() {
  clearTimeout(updatePollTimer);
  updatePollTimer = setTimeout(async () => {
    await refreshUpdateStatus();
    const st = state.updateStatus;
    if (st && ["downloading", "verifying", "installing"].includes(st.state)) {
      pollUpdateStatus();
    } else if (st && st.state === "installed" && !$("#update-modal").hidden) {
      $("#update-cancel").focus();
    }
  }, 400);
}

$("#update-banner-btn").addEventListener("click", openUpdateModal);
$("#open-update-modal-btn").addEventListener("click", openUpdateModal);
$("#check-updates-btn").addEventListener("click", () => checkUpdates(true));
$("#update-cancel").addEventListener("click", closeUpdateModal);
$("#update-modal").addEventListener("click", (event) => {
  if (event.target.id === "update-modal") closeUpdateModal();
});
$("#update-confirm").addEventListener("click", async () => {
  const res = await api("/api/update/start", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ confirmed: true }),
  });
  state.updateStatus = res;
  renderUpdateUI();
  pollUpdateStatus();
});
$("#update-release-page").addEventListener("click", async () => {
  const res = await api("/api/update/release-page", { method: "POST" });
  if (res && !res.ok && res.message) toast(res.message);
});
$("#update-restart").addEventListener("click", () => {
  const hasActiveGame = state.games.some(
    (g) => g.activity && g.activity.state === "launching"
  );
  const text = hasActiveGame
    ? "Há um jogo aberto recentemente. Feche-o antes ou confirme para reiniciar apenas o NexoPlay agora."
    : "Reiniciar o NexoPlay agora para abrir na versão atualizada?";
  askConfirm("Reiniciar NexoPlay?", text, async () => {
    await api("/api/update/restart", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ confirmed: true }),
    });
  });
});
