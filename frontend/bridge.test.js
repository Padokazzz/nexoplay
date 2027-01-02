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

test("bodyOf interpreta JSON e tolera lixo", () => {
  assert.deepEqual(bodyOf({ body: '{"id":"x"}' }), { id: "x" });
  assert.equal(bodyOf({ body: "não-json" }), null);
  assert.equal(bodyOf(undefined), null);
});
