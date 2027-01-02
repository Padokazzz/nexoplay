"use strict";
/* Testes da ponte interface/núcleo (node --test frontend/). */
const test = require("node:test");
const assert = require("node:assert/strict");
const { routeFor, bodyOf } = require("./bridge.js");

test("rotas conhecidas viram comandos Tauri", () => {
  assert.equal(routeFor("/api/games").command, "get_library");
  assert.equal(routeFor("/api/refresh", { method: "POST" }).command, "refresh_library");
  assert.equal(routeFor("/api/config").command, "get_config");
  assert.equal(routeFor("/api/config", { method: "POST" }).command, "update_config");
  assert.equal(routeFor("/api/launch", { method: "POST" }).command, "launch_game");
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

test("bodyOf interpreta JSON e tolera lixo", () => {
  assert.deepEqual(bodyOf({ body: '{"id":"x"}' }), { id: "x" });
  assert.equal(bodyOf({ body: "não-json" }), null);
  assert.equal(bodyOf(undefined), null);
});
