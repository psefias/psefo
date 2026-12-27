// The Psefo kernel away from the page: a question that takes too long is stopped with its worker, and the page goes on.
// Nothing leaves the browser: this file reads the kernel beside it and answers its own page.
import init, { ask, check_full, diagnose, fmt } from './wasm/psefo_wasm.js';

const doors = { ask, check_full, diagnose, fmt };
const ready = init();
ready.then(() => postMessage({ ready: true }), () => postMessage({ ready: false }));
onmessage = async ({ data: { id, door, args } }) => {
  try {
    await ready;
    postMessage({ id, answer: doors[door](...args) });
  } catch (e) {
    postMessage({ id, error: String(e) });
  }
};
