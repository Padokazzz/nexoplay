"use strict";
/* Testes da repetição de gamepad da interface (node --test). */
const test = require("node:test");
const assert = require("node:assert/strict");
const {
  PAD_REPEAT_DELAY_MS,
  PAD_REPEAT_INTERVAL_MS,
  createPadRepeater,
} = require("./pad_repeat.js");

test("direcional e rolagem repetem após delay e param ao soltar", () => {
  const pad = createPadRepeater();
  const fired = [];
  const fire = (a) => fired.push(a);

  pad.update("right", true, 0, fire, true);
  assert.deepEqual(fired, ["right"]);

  pad.update("right", true, PAD_REPEAT_DELAY_MS - 1, fire, true);
  assert.deepEqual(fired, ["right"]);

  pad.update("right", true, PAD_REPEAT_DELAY_MS, fire, true);
  assert.deepEqual(fired, ["right", "right"]);

  pad.update("right", true, PAD_REPEAT_DELAY_MS + PAD_REPEAT_INTERVAL_MS, fire, true);
  assert.deepEqual(fired, ["right", "right", "right"]);

  pad.update("right", false, 600, fire, true);
  pad.update("right", true, 1000, fire, true);
  assert.equal(fired.length, 4);
});

test("botão pontual não repete ao segurar", () => {
  const pad = createPadRepeater();
  const fired = [];
  pad.update("confirm", true, 0, (a) => fired.push(a), false);
  pad.update("confirm", true, 2000, (a) => fired.push(a), false);
  assert.deepEqual(fired, ["confirm"]);
});
