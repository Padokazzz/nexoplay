"use strict";
/* Repetição de direcional e rolagem para a Web Gamepad API de reserva,
   com o mesmo ritmo do núcleo Rust (400 ms inicial, 140 ms repetição). */

const PAD_DEADZONE = 0.55;
const PAD_REPEAT_DELAY_MS = 400;
const PAD_REPEAT_INTERVAL_MS = 140;

function createPadRepeater() {
  const held = new Map();

  function update(name, down, now, onFire, repeatable = false) {
    if (!down) {
      held.delete(name);
      return;
    }
    const entry = held.get(name);
    if (!entry) {
      held.set(name, { nextAt: now + PAD_REPEAT_DELAY_MS });
      onFire(name);
      return;
    }
    if (repeatable && now >= entry.nextAt) {
      entry.nextAt = now + PAD_REPEAT_INTERVAL_MS;
      onFire(name);
    }
  }

  function reset() {
    held.clear();
  }

  return { update, reset };
}

if (typeof module !== "undefined" && module.exports) {
  module.exports = {
    PAD_DEADZONE,
    PAD_REPEAT_DELAY_MS,
    PAD_REPEAT_INTERVAL_MS,
    createPadRepeater,
  };
}
