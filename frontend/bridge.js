"use strict";
/* Ponte entre a interface e o núcleo.
   Dentro do app Tauri, as chamadas viram comandos Rust
   (get_library, launch_game...). Fora dele (servidor Python da
   v0.1.0 ou navegador), cai para a API HTTP /api/*. O contrato é o
   mesmo nos dois caminhos. */

const ROUTES = {
  "GET /api/games": { command: "get_library" },
  "POST /api/refresh": { command: "refresh_library" },
  "GET /api/config": { command: "get_config" },
  "GET /api/cover": {
    command: "get_cover",
    args: (body, query) => ({ id: (query && query.get("id")) || "" }),
  },
  "POST /api/config": {
    command: "update_config",
    args: (body) => ({ values: body || {} }),
  },
  "POST /api/launch": {
    command: "launch_game",
    args: (body) => ({ id: (body && body.id) || "" }),
  },
  "GET /api/activity": { command: "get_activity" },
  "POST /api/favorite": {
    command: "toggle_favorite",
    args: (body) => ({ id: (body && body.id) || "" }),
  },
  "POST /api/collections/create": {
    command: "create_collection",
    args: (body) => ({ name: (body && body.name) || "" }),
  },
  "POST /api/collections/delete": {
    command: "delete_collection",
    args: (body) => ({ name: (body && body.name) || "" }),
  },
  "POST /api/collections/toggle": {
    command: "toggle_collection_game",
    args: (body) => ({
      name: (body && body.name) || "",
      id: (body && body.id) || "",
    }),
  },
  "POST /api/uninstall": {
    command: "uninstall_game",
    args: (body) => ({
      id: (body && body.id) || "",
      confirmed: Boolean(body && body.confirmed),
    }),
  },
  "POST /api/install": {
    command: "install_game",
    args: (body) => ({ id: (body && body.id) || "" }),
  },
  "GET /api/power": { command: "get_power_state" },
  "POST /api/power": {
    command: "execute_power_action",
    args: (body) => ({
      intent: (body && body.intent) || "",
      confirmed: Boolean(body && body.confirmed),
    }),
  },
  "POST /api/update/check": {
    command: "check_updates",
    args: (body) => ({ manual: Boolean(body && body.manual) }),
  },
  "GET /api/update/status": { command: "get_update_status" },
  "POST /api/update/start": {
    command: "start_update",
    args: (body) => ({ confirmed: Boolean(body && body.confirmed) }),
  },
  "POST /api/update/release-page": { command: "open_release_page" },
  "POST /api/update/restart": {
    command: "restart_app",
    args: (body) => ({ confirmed: Boolean(body && body.confirmed) }),
  },
};

function routeFor(path, options) {
  const method = ((options && options.method) || "GET").toUpperCase();
  const cleanPath = String(path).split("?")[0];
  return ROUTES[`${method} ${cleanPath}`] || null;
}

function queryOf(path) {
  const index = String(path).indexOf("?");
  return new URLSearchParams(index >= 0 ? String(path).slice(index + 1) : "");
}

function bodyOf(options) {
  if (!options || !options.body) return null;
  try {
    return JSON.parse(options.body);
  } catch {
    return null;
  }
}

async function api(path, options) {
  const invoke =
    typeof window !== "undefined" &&
    window.__TAURI__ &&
    window.__TAURI__.core &&
    window.__TAURI__.core.invoke;
  const route = routeFor(path, options);
  if (invoke && route) {
    return invoke(route.command, route.args ? route.args(bodyOf(options), queryOf(path)) : {});
  }
  const response = await fetch(path, options);
  return response.json();
}

if (typeof module !== "undefined" && module.exports) {
  module.exports = { ROUTES, routeFor, bodyOf, queryOf };
}
