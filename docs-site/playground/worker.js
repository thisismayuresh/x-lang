/* ES-module Web Worker: run X programs with the Rust WASM runtime.

   playground.js posts `boot` once at spawn, then `run` / `check` / `format`
   messages; every message replies with an `{ id, type }` envelope:
   `progress` first, then `result` or `error`. The worker owns
   `xrs.wasm` (the cdylib build of the `x-lang` crate) and stages each
   project through its C-ABI exports. */

"use strict";

var encoder = new TextEncoder();
var decoder = new TextDecoder();
var wasm = null;

function post(id, payload) {
  self.postMessage(Object.assign({ id: id }, payload));
}

function errorMessage(error) {
  return String((error && error.message) || error);
}

/* ---- xrs.wasm loading ---- */

function requiredExports() {
  return [
    "memory",
    "xrs_alloc",
    "xrs_dealloc",
    "xrs_reset",
    "xrs_set_entry",
    "xrs_add_file",
    "xrs_set_config",
    "xrs_execute",
    "xrs_check",
    "xrs_format",
    "xrs_result_len"
  ];
}

async function loadWasm() {
  /* xrs.wasm sits at the site root (docs-site/xrs.wasm), one level above
     this worker (docs-site/playground/worker.js). */
  var url = new URL("../xrs.wasm", self.location.href).href;
  var response;
  try {
    response = await fetch(url, { cache: "no-store" });
  } catch (fetchError) {
    throw new Error(
      "Could not fetch " + url + " (" + errorMessage(fetchError) + "). " +
      "Serve the repo over HTTP: python3 -m http.server 8080, then open " +
      "http://127.0.0.1:8080/docs-site/playground.html"
    );
  }
  if (!response.ok) {
    throw new Error(
      "HTTP " + response.status + " for " + url + ". Rebuild it with: " +
      "cargo build --release --target wasm32-unknown-unknown --lib && " +
      "cp target/wasm32-unknown-unknown/release/x_lang.wasm docs-site/xrs.wasm"
    );
  }
  var bytes = await response.arrayBuffer();
  var instance;
  try {
    instance = (await WebAssembly.instantiate(bytes, {})).instance;
  } catch (instantiateError) {
    throw new Error("xrs.wasm failed to instantiate: " + errorMessage(instantiateError));
  }
  requiredExports().forEach(function (name) {
    var present = name === "memory"
      ? instance.exports.memory instanceof WebAssembly.Memory
      : typeof instance.exports[name] === "function";
    if (!present) {
      throw new Error("xrs.wasm is missing the export '" + name + "'");
    }
  });
  wasm = instance.exports;
}

function boot() {
  return wasm ? Promise.resolve() : loadWasm();
}

/* ---- C-ABI helpers ---- */

function allocString(text) {
  var bytes = encoder.encode(text);
  var pointer = wasm.xrs_alloc(bytes.length);
  if (bytes.length) {
    new Uint8Array(wasm.memory.buffer, pointer, bytes.length).set(bytes);
  }
  return { pointer: pointer, length: bytes.length };
}

function free(buffer) {
  wasm.xrs_dealloc(buffer.pointer, buffer.length);
}

function takeResult(pointer) {
  var length = wasm.xrs_result_len();
  return decoder.decode(new Uint8Array(wasm.memory.buffer, pointer, length));
}

/* ---- program execution ---- */

function stageProject(files, entry, config) {
  wasm.xrs_reset();
  var staged = [];
  (files || []).forEach(function (file) {
    var name = allocString(String((file && file.name) || ""));
    var content = allocString(String((file && file.content) || ""));
    wasm.xrs_add_file(name.pointer, name.length, content.pointer, content.length);
    staged.push(name, content);
  });
  var entryBuffer = allocString(entry || "main.x");
  wasm.xrs_set_entry(entryBuffer.pointer, entryBuffer.length);
  staged.push(entryBuffer);

  // The panel's x.toml travels with every run; an absent/empty string
  // clears back to the interpreter defaults. Parse failures come back
  // from xrs_execute as an error block (file: x.toml), like the CLI's
  // config-error report.
  var configBuffer = allocString(String(config || ""));
  wasm.xrs_set_config(configBuffer.pointer, configBuffer.length);
  free(configBuffer);
  return staged;
}

function runProgram(files, entry, config) {
  var staged = stageProject(files, entry, config);
  var started = performance.now();
  var pointer = wasm.xrs_execute();
  var json = takeResult(pointer);
  staged.forEach(free);

  var result = JSON.parse(json);
  result.durationMs = Math.round((performance.now() - started) * 1000) / 1000;
  return result;
}

function checkProgram(files, entry, config) {
  var staged = stageProject(files, entry, config);
  var started = performance.now();
  var pointer = wasm.xrs_check();
  var json = takeResult(pointer);
  staged.forEach(free);

  var result = JSON.parse(json);
  result.durationMs = Math.round((performance.now() - started) * 1000) / 1000;
  return result;
}

function formatSource(source, name) {
  var buffer = allocString(String(source || ""));
  var pointer = wasm.xrs_format(buffer.pointer, buffer.length);
  var json = takeResult(pointer);
  free(buffer);
  return JSON.parse(json);
}

/* ---- message protocol ---- */

self.addEventListener("message", async function (event) {
  var data = event.data || {};

  if (data.type === "boot") {
    boot().then(
      function () {
        post("boot", { type: "ready" });
      },
      function (error) {
        post("boot", { type: "error", message: errorMessage(error) });
      }
    );
    return;
  }

  if (data.type !== "run" && data.type !== "check" && data.type !== "format") {
    return;
  }

  var id = data.id;
  try {
    await boot();
    post(id, { type: "progress", stage: data.type });
    if (data.type === "format") {
      post(id, { type: "result", result: formatSource(data.source, data.name) });
    } else if (data.type === "check") {
      post(id, {
        type: "result",
        result: checkProgram(data.files, data.entry, data.config)
      });
    } else {
      post(id, {
        type: "result",
        result: runProgram(data.files, data.entry, data.config)
      });
    }
  } catch (error) {
    post(id, {
      type: "error",
      message: errorMessage(error),
      stack: String((error && error.stack) || "")
    });
  }
});
