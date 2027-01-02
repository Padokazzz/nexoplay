"use strict";
/* Testes da ponte interface/núcleo (node --test frontend/). */
const test = require("node:test");
const assert = require("node:assert/strict");
const { routeFor, bodyOf, queryOf } = require("./bridge.js");

test("rotas conhecidas viram comandos Tauri", () => {
  assert.equal(routeFor("/api/games").command, "get_library");
  assert.equal(routeFor("/api/refresh", { method: "POST" }).command, "refresh_library");
  assert.equal(routeFor("/api/config").command, "get_config");
  assert.equal(routeFor("/api/config", { method: "POST" }).command, "update_config");
  assert.equal(routeFor("/api/launch", { method: "POST" }).command, "launch_game");
});

test("capa local é pedida só pelo id do jogo", () => {
  const route = routeFor("/api/cover?id=roms%3Asnes%3AChrono%20Trigger.sfc");
  assert.equal(route.command, "get_cover");
  assert.deepEqual(route.args(null, queryOf("/api/cover?id=roms%3Asnes%3Ax.sfc")), {
    id: "roms:snes:x.sfc",
  });
  assert.deepEqual(route.args(null, queryOf("/api/cover")), { id: "" });
});

test("rota desconhecida cai para HTTP (null)", () => {
  assert.equal(routeFor("/api/inexistente"), null);
  assert.equal(routeFor("/api/games", { method: "DELETE" }), null);
});

test("launch envia só o id do jogo", () => {
  const route = routeFor("/api/launch", { method: "POST" });
  assert.deepEqual(route.args({ id: "steam:440", comando: "rm -rf" }), { id: "steam:440" });
  assert.deepEqual(route.args(null), { id: "" });
});

test("install envia só o id do jogo", () => {
  const route = routeFor("/api/install", { method: "POST" });
  assert.equal(route.command, "install_game");
  assert.deepEqual(route.args({ id: "heroic:epic:abc", comando: "rm -rf" }), {
    id: "heroic:epic:abc",
  });
  assert.deepEqual(route.args(null), { id: "" });
});

test("atividade, favorito e desinstalar só pelo id", () => {
  assert.equal(routeFor("/api/activity").command, "get_activity");
  const fav = routeFor("/api/favorite", { method: "POST" });
  assert.deepEqual(fav.args({ id: "steam:440", comando: "x" }), { id: "steam:440" });
  const un = routeFor("/api/uninstall", { method: "POST" });
  assert.equal(un.command, "uninstall_game");
  assert.deepEqual(un.args({ id: "steam:440" }), { id: "steam:440", confirmed: false });
  assert.deepEqual(un.args({ id: "steam:440", confirmed: true, comando: "rm" }), {
    id: "steam:440",
    confirmed: true,
  });
});

test("coleções enviam só nome e id do jogo", () => {
  const create = routeFor("/api/collections/create", { method: "POST" });
  assert.equal(create.command, "create_collection");
  assert.deepEqual(create.args({ name: "Co-op", extra: 1 }), { name: "Co-op" });

  const del = routeFor("/api/collections/delete", { method: "POST" });
  assert.equal(del.command, "delete_collection");
  assert.deepEqual(del.args({ name: "Co-op" }), { name: "Co-op" });

  const toggle = routeFor("/api/collections/toggle", { method: "POST" });
  assert.equal(toggle.command, "toggle_collection_game");
  assert.deepEqual(toggle.args({ name: "Co-op", id: "steam:440", comando: "x" }), {
    name: "Co-op",
    id: "steam:440",
  });
});

test("energia envia só intenção e confirmação", () => {
  assert.equal(routeFor("/api/power").command, "get_power_state");
  const power = routeFor("/api/power", { method: "POST" });
  assert.equal(power.command, "execute_power_action");
  assert.deepEqual(power.args({ intent: "shutdown", comando: "rm -rf" }), {
    intent: "shutdown",
    confirmed: false,
  });
  assert.deepEqual(power.args({ intent: "reboot", confirmed: true, extra: 1 }), {
    intent: "reboot",
    confirmed: true,
  });
});

test("atualização envia só intenção e confirmação", () => {
  const check = routeFor("/api/update/check", { method: "POST" });
  assert.equal(check.command, "check_updates");
  assert.deepEqual(check.args({ manual: true, url: "http://mal" }), { manual: true });

  assert.equal(routeFor("/api/update/status").command, "get_update_status");

  const start = routeFor("/api/update/start", { method: "POST" });
  assert.equal(start.command, "start_update");
  assert.deepEqual(start.args({ confirmed: false, url: "http://mal" }), { confirmed: false });
  assert.deepEqual(start.args({ confirmed: true }), { confirmed: true });

  assert.equal(routeFor("/api/update/release-page", { method: "POST" }).command, "open_release_page");

  const restart = routeFor("/api/update/restart", { method: "POST" });
  assert.equal(restart.command, "restart_app");
  assert.deepEqual(restart.args({ confirmed: true }), { confirmed: true });
});

test("bodyOf interpreta JSON e tolera lixo", () => {
  assert.deepEqual(bodyOf({ body: '{"id":"x"}' }), { id: "x" });
  assert.equal(bodyOf({ body: "não-json" }), null);
  assert.equal(bodyOf(undefined), null);
});
