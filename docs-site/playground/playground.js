/* X playground UI: multi-file editor (Monaco), formatter, interactive Xterm terminal, Rust WASM worker host. */

/* global require, monaco, X_PLAYGROUND_EXAMPLES, Terminal, FitAddon */

"use strict";

(function () {
  var RUN_TIMEOUT_MS = 15000;
  var MAX_FILES = 5;
  var DEFAULT_ENTRY = "main.x";
  var MONACO_BASE = "playground/monaco/vs";
  var X_VERSION = "0.2.0";
  var TERMINAL_HISTORY_LIMIT = 100;
  var TERMINAL_COMMANDS = [
    "help", "version", "run", "check", "format", "fmt",
    "repl", "test", "watch", "clear", "cls"
  ];
  var TERMINAL_FLAGS = ["--help", "-h", "--version", "-V"];
  var FULLSCREEN_STORAGE_KEY = "x-playground-fullscreen";

  var editor = null;
  var models = Object.create(null);
  var worker = null;
  var workerReady = false;
  var pendingRunId = 0;
  var activeRunId = 0;
  var runTimer = null;
  var bootMessageId = "boot";
  var lastRunStrict = false;
  var project = { files: [{ name: DEFAULT_ENTRY, content: "" }], active: 0 };
  var suppressChange = false;
  var outputTerminal = null;
  var terminalHasError = false;
  var terminalCommand = "";
  var terminalHistory = [];
  var terminalHistoryIndex = 0;
  var terminalBusy = false;
  var terminalPromptVisible = false;
  var replMode = false;
  var replSource = "";
  var replPending = "";
  var replCandidate = "";
  var replContinuation = false;
  var watchEntry = null;
  var watchTimer = null;
  var activeRequestKind = "run";
  var formatTarget = null;
  var formatFromTerminal = false;
  var checkTarget = null;
  var fullscreenMode = "";

  var els = {};

  function $(id) {
    return document.getElementById(id);
  }

  function setFatal(message) {
    if (!els.fatal) {
      return;
    }
    els.fatal.textContent = message || "";
    if (message) {
      els.fatal.hidden = false;
      try {
        console.error("[playground]", message);
      } catch (ignore) { /* no console */ }
    } else {
      els.fatal.hidden = true;
    }
  }

  function clearFatal() {
    setFatal("");
  }

  function monacoThemeName() {
    return currentTheme() === "dark" ? "vs-dark" : "vs";
  }

  function setThemeOnEditor(theme) {
    if (window.monaco) {
      monaco.editor.setTheme(theme === "dark" ? "vs-dark" : "vs");
    }
  }

  function themeValue(styles, name, fallback) {
    var value = (styles.getPropertyValue(name) || "").trim();
    return value || fallback;
  }

  function terminalTheme() {
    var styles = getComputedStyle(document.documentElement);
    var background = themeValue(styles, "--output-bg",
      themeValue(styles, "--bg", "#151515"));
    var foreground = themeValue(styles, "--code-text",
      themeValue(styles, "--text", "#d8d8d6"));
    var dark = currentTheme() === "dark";
    var red = dark ? "#ff8f8f" : "#b3261e";
    var green = dark ? "#8fd98f" : "#1a7020";
    var blue = dark ? "#8ab8ff" : "#1355b3";
    var cyan = dark ? "#7adbe0" : "#0d6a72";
    var yellow = themeValue(styles, "--fn", "#d9a44a");
    var magenta = themeValue(styles, "--dec", "#e0a176");
    return {
      background: background,
      foreground: foreground,
      cursor: themeValue(styles, "--accent", foreground),
      cursorAccent: background,
      selectionBackground: themeValue(styles, "--accent-soft", "#444444"),
      black: foreground,
      red: red,
      green: green,
      yellow: yellow,
      blue: blue,
      magenta: magenta,
      cyan: cyan,
      white: foreground,
      brightBlack: themeValue(styles, "--muted", "#97979b"),
      brightRed: red,
      brightGreen: green,
      brightYellow: yellow,
      brightBlue: blue,
      brightMagenta: magenta,
      brightCyan: cyan,
      brightWhite: themeValue(styles, "--text", foreground)
    };
  }

  function syncTerminalThemes() {
    var theme = terminalTheme();
    if (outputTerminal) {
      outputTerminal.options.theme = theme;
    }
  }

  function createTerminal(host, options) {
    if (!host || typeof Terminal !== "function") {
      return null;
    }
    var terminal = new Terminal(Object.assign({
      convertEol: true,
      disableStdin: false,
      cursorBlink: true,
      cursorStyle: "block",
      fontFamily: "ui-monospace, SFMono-Regular, Menlo, Consolas, monospace",
      fontSize: 13,
      lineHeight: 1.45,
      scrollback: 5000,
      theme: terminalTheme()
    }, options || {}));
    var fit = null;
    if (typeof FitAddon !== "undefined" && FitAddon && FitAddon.FitAddon) {
      fit = new FitAddon.FitAddon();
      terminal.loadAddon(fit);
    }
    terminal.open(host);
    function fitNow() {
      if (fit) {
        try {
          fit.fit();
        } catch (ignore) { /* hidden host or zero metrics */ }
      }
    }
    requestAnimationFrame(fitNow);
    if (typeof ResizeObserver === "function") {
      new ResizeObserver(fitNow).observe(host);
    } else {
      window.addEventListener("resize", fitNow);
    }
    return { terminal: terminal, fit: fit };
  }

  function initOutputTerminal() {
    var created = createTerminal($("output"), {
      fontSize: 13.5,
      scrollback: 5000
    });
    if (created) {
      outputTerminal = created.terminal;
      outputTerminal.onData(handleTerminalData);
      var host = $("output");
      if (host) {
        host.addEventListener("mousedown", function () {
          outputTerminal.focus();
        });
      }
    }
  }

  function clearOutput() {
    if (outputTerminal) {
      outputTerminal.reset();
    } else if (els.output) {
      els.output.textContent = "";
    }
    terminalHasError = false;
  }

  function writeOutput(text, dim) {
    if (outputTerminal) {
      outputTerminal.write(dim ? "\x1b[2m" + text + "\x1b[0m" : text);
    } else if (els.output) {
      els.output.textContent += stripAnsi(text);
    }
  }

  /* ---------- terminal command mode ---------- */

  function terminalPromptText() {
    if (!replMode) {
      return "x> ";
    }
    return replContinuation ? "... " : ">> ";
  }

  function showTerminalPrompt(first) {
    terminalBusy = false;
    if (!outputTerminal) {
      return;
    }
    terminalCommand = "";
    terminalHistoryIndex = terminalHistory.length;
    terminalPromptVisible = true;
    outputTerminal.write((first ? "" : "\r\n") + terminalPromptText());
  }

  function commonPrefix(items) {
    if (!items.length) {
      return "";
    }
    var prefix = items[0];
    for (var i = 1; i < items.length; i += 1) {
      while (prefix && items[i].toLowerCase().indexOf(prefix.toLowerCase()) !== 0) {
        prefix = prefix.slice(0, -1);
      }
    }
    return prefix;
  }

  function terminalTokenContext(line) {
    var match = /(?:^|\s)(\S*)$/.exec(line);
    var token = match ? match[1] : "";
    var start = line.length - token.length;
    return {
      token: token,
      before: line.slice(0, start).trim()
    };
  }

  function terminalFileNames() {
    return project.files.map(function (file) { return file.name; });
  }

  function uniqueSorted(items) {
    var seen = Object.create(null);
    var out = [];
    items.forEach(function (item) {
      var key = item.toLowerCase();
      if (!seen[key]) {
        seen[key] = true;
        out.push(item);
      }
    });
    out.sort(function (a, b) { return a.localeCompare(b); });
    return out;
  }

  function terminalCompletions(line) {
    var context = terminalTokenContext(line);
    var token = context.token;
    var before = context.before;
    var pool = [];
    var commandPosition = before === "" || before === "x" || before === "xrs" ||
      before === "./x";

    if (commandPosition) {
      pool = TERMINAL_COMMANDS.concat(TERMINAL_FLAGS, terminalFileNames());
    } else {
      var words = before.split(/\s+/);
      var command = words[0] === "x" || words[0] === "xrs" || words[0] === "./x"
        ? words[1]
        : words[0];
      if (["run", "check", "format", "fmt", "test", "watch"].indexOf(command) !== -1) {
        pool = terminalFileNames();
        if (command === "watch") {
          pool = pool.concat(["off", "stop"]);
        }
      }
    }

    var lowered = token.toLowerCase();
    return uniqueSorted(pool.filter(function (item) {
      return item.toLowerCase().indexOf(lowered) === 0 &&
        item.toLowerCase() !== lowered;
    }));
  }

  function terminalSuggestion(line) {
    if (replMode || !line) {
      return "";
    }
    var context = terminalTokenContext(line);
    var matches = terminalCompletions(line);
    if (matches.length === 1) {
      return matches[0].slice(context.token.length);
    }
    if (matches.length > 1) {
      var prefix = commonPrefix(matches);
      return prefix.length > context.token.length
        ? prefix.slice(context.token.length)
        : "";
    }
    var lowered = line.toLowerCase();
    for (var i = terminalHistory.length - 1; i >= 0; i -= 1) {
      var entry = terminalHistory[i];
      if (entry.length > line.length && entry.toLowerCase().indexOf(lowered) === 0) {
        return entry.slice(line.length);
      }
    }
    return "";
  }

  function redrawTerminalLine(includeSuggestion) {
    if (!outputTerminal) {
      return;
    }
    var suggestion = includeSuggestion === false ? "" : terminalSuggestion(terminalCommand);
    outputTerminal.write("\r\x1b[2K" + terminalPromptText() + terminalCommand);
    if (suggestion) {
      outputTerminal.write("\x1b[2m" + suggestion + "\x1b[0m");
      outputTerminal.write("\x1b[" + suggestion.length + "D");
    }
  }

  function handleTerminalTab() {
    if (replMode) {
      return;
    }
    var context = terminalTokenContext(terminalCommand);
    var matches = terminalCompletions(terminalCommand);
    if (matches.length === 1) {
      terminalCommand += matches[0].slice(context.token.length);
      redrawTerminalLine();
      return;
    }
    if (matches.length > 1) {
      var prefix = commonPrefix(matches);
      if (prefix.length > context.token.length) {
        terminalCommand += prefix.slice(context.token.length);
        redrawTerminalLine();
        return;
      }
      outputTerminal.write("\r\n" + matches.join("  ") + "\r\n");
      redrawTerminalLine();
      return;
    }
    var suggestion = terminalSuggestion(terminalCommand);
    if (suggestion) {
      terminalCommand += suggestion;
      redrawTerminalLine();
    }
  }

  function finishTerminalCommand() {
    showTerminalPrompt(false);
  }

  function terminalError(message) {
    writeOutput(paint("1;31", message), false);
    finishTerminalCommand();
  }

  function splitCommandLine(line) {
    var tokens = [];
    var current = "";
    var quote = null;
    for (var i = 0; i < line.length; i += 1) {
      var ch = line[i];
      if (quote) {
        if (ch === quote) {
          quote = null;
        } else {
          current += ch;
        }
      } else if (ch === '"' || ch === "'") {
        quote = ch;
      } else if (/\s/.test(ch)) {
        if (current) {
          tokens.push(current);
          current = "";
        }
      } else {
        current += ch;
      }
    }
    if (current) {
      tokens.push(current);
    }
    return tokens;
  }

  function findProjectFile(name) {
    var raw = String(name || "").trim();
    if (!raw) {
      return null;
    }
    var candidates = [raw];
    if (!/\.x$/i.test(raw)) {
      candidates.push(raw + ".x");
    }
    var safe = safeFileName(raw);
    if (candidates.indexOf(safe) === -1) {
      candidates.push(safe);
    }
    for (var c = 0; c < candidates.length; c += 1) {
      var wanted = candidates[c];
      for (var i = 0; i < project.files.length; i += 1) {
        if (project.files[i].name === wanted) {
          return project.files[i];
        }
      }
      for (var j = 0; j < project.files.length; j += 1) {
        if (project.files[j].name.toLowerCase() === wanted.toLowerCase()) {
          return project.files[j];
        }
      }
    }
    return null;
  }

  function contentForProjectFile(file) {
    if (!file) {
      return "";
    }
    if (file === activeFile() && editor && editor.getModel()) {
      return editor.getModel().getValue();
    }
    return file.content || "";
  }

  function terminalHelpText() {
    return [
      "X language playground CLI",
      "",
      "Usage:",
      "  x <file.x>             Run a file",
      "  x run [file.x]         Run a file (default: main.x)",
      "  x check [file.x]       Lex and parse only; report syntax errors",
      "  x format [file.x]      Format a file",
      "  x repl                 Start a browser REPL (multiline)",
      "  x test [file.x]        Run a file (browser test mapping)",
      "  x watch [file.x]       Re-run after editor changes",
      "  x watch off            Stop watching",
      "  x version              Print the version",
      "  x help                 Show this help",
      "",
      "Tab completes commands, files, and history; suggestions appear dim.",
      "REPL: .exit, exit, or Ctrl+D/Ctrl+Z leaves; Ctrl+C cancels continuation.",
      "Ctrl+C interrupts a running program."
    ].join("\n");
  }

  function printTerminalHelp() {
    writeOutput(terminalHelpText(), false);
    finishTerminalCommand();
  }

  function terminalRun(name) {
    var wanted = name || entryFileName();
    var file = findProjectFile(wanted);
    if (!file) {
      terminalError("x: cannot read '" + wanted + "': no such file");
      return;
    }
    run(file.name);
  }

  function terminalTest(name) {
    var wanted = name || activeFile().name;
    var file = findProjectFile(wanted);
    if (!file) {
      terminalError("x: cannot read '" + wanted + "': no such file");
      return;
    }
    run(file.name);
  }

  function terminalCheck(name) {
    var wanted = name || activeFile().name;
    var file = findProjectFile(wanted);
    if (!file) {
      terminalError("x: cannot read '" + wanted + "': no such file");
      return;
    }
    if (!worker) {
      spawnWorker();
    }
    checkTarget = file.name;
    activeRequestKind = "check";
    activeRunId = nextMessageId();
    terminalBusy = true;
    els.run.disabled = true;
    if (els.format) {
      els.format.removeAttribute("data-busy");
    }
    setStatus("Checking " + file.name + "…", "busy");
    worker.postMessage({
      type: "check",
      id: activeRunId,
      files: [{ name: file.name, content: contentForProjectFile(file) }],
      entry: file.name,
      config: configText()
    });
    armRunTimer();
  }

  function terminalFormat(name) {
    var wanted = name || activeFile().name;
    var file = findProjectFile(wanted);
    if (!file) {
      terminalError("x: cannot read '" + wanted + "': no such file");
      return;
    }
    formatFile(file.name, true);
  }

  function terminalWatch(name) {
    var raw = String(name || "").trim();
    if (raw === "off" || raw === "stop") {
      watchEntry = null;
      if (watchTimer) {
        clearTimeout(watchTimer);
        watchTimer = null;
      }
      writeOutput("Stopped watching.", false);
      finishTerminalCommand();
      return;
    }
    var file = raw ? findProjectFile(raw) : activeFile();
    if (!file) {
      terminalError("x: cannot read '" + (raw || activeFile().name) + "': no such file");
      return;
    }
    watchEntry = file.name;
    writeOutput("Watching " + file.name + ". Edit it to re-run; x watch off stops.", false);
    finishTerminalCommand();
  }

  function scheduleWatchRun() {
    if (!watchEntry) {
      return;
    }
    if (watchTimer) {
      clearTimeout(watchTimer);
    }
    watchTimer = setTimeout(function () {
      watchTimer = null;
      if (watchEntry) {
        run(watchEntry);
      }
    }, 500);
  }

  function leaveTerminalRepl() {
    replMode = false;
    replSource = "";
    replPending = "";
    replCandidate = "";
    replContinuation = false;
    writeOutput("Leaving REPL.", false);
    finishTerminalCommand();
  }

  function startTerminalRepl() {
    replMode = true;
    replSource = "";
    replPending = "";
    replCandidate = "";
    replContinuation = false;
    terminalHistory = [];
    terminalHistoryIndex = 0;
    clearOutput();
    writeOutput("X REPL (browser). Type .exit, exit, or Ctrl+D/Ctrl+Z to leave.", false);
    showTerminalPrompt(false);
  }

  function replErrorIsIncomplete(error, source) {
    var message = String((error && error.message) || "").toLowerCase();
    if (/unexpected end of file|unexpected token ['"]?eof|unterminated (template literal|template interpolation|block comment)|expected ['"]?\}['"]? after type body|expected ['"]?\{['"]? before block/.test(message)) {
      return true;
    }
    var lines = String(source || "").split("\n");
    var line = error && error.line;
    if (typeof line !== "number") {
      return false;
    }
    if (line > lines.length) {
      return true;
    }
    if (line === lines.length) {
      var column = typeof error.column === "number" ? error.column : 0;
      return column >= lines[lines.length - 1].length + 1;
    }
    return false;
  }

  function runReplSource() {
    if (!worker) {
      spawnWorker();
    }
    activeRequestKind = "repl";
    activeRunId = nextMessageId();
    terminalBusy = true;
    els.run.disabled = true;
    if (els.format) {
      els.format.removeAttribute("data-busy");
    }
    setStatus("Running REPL…", "busy");
    worker.postMessage({
      type: "run",
      id: activeRunId,
      files: [{ name: "repl.x", content: replSource }],
      entry: "repl.x",
      config: configText()
    });
    armRunTimer();
  }

  function handleReplCheckResult(result) {
    var errors = result && result.errors ? result.errors : [];
    var incomplete = !result.ok && errors.length && errors.every(function (error) {
      return replErrorIsIncomplete(error, replCandidate);
    });
    if (result.ok) {
      replSource = replCandidate;
      replPending = "";
      replCandidate = "";
      replContinuation = false;
      runReplSource();
      return;
    }
    if (incomplete) {
      replContinuation = true;
      setStatus("REPL — continue input", "idle");
      showTerminalPrompt(false);
      return;
    }
    terminalHasError = true;
    var blocks = errors.map(function (error) { return renderDiagnostic(error); });
    writeOutput(blocks.join("\n\n") || "REPL check failed.", false);
    replPending = "";
    replCandidate = "";
    replContinuation = false;
    setStatus("REPL syntax error", "error");
    finishTerminalCommand();
  }

  function handleReplLine(line) {
    var trimmed = line.trim();
    if (trimmed === ".exit" || trimmed === ".quit" || trimmed === ":q" ||
        trimmed === "exit" || trimmed === "quit") {
      leaveTerminalRepl();
      return;
    }
    if (!trimmed && !replPending) {
      showTerminalPrompt(true);
      return;
    }
    replPending += (replPending ? "\n" : "") + line;
    replCandidate = replSource ? replSource + "\n" + replPending : replPending;
    if (!worker) {
      spawnWorker();
    }
    activeRequestKind = "repl-check";
    activeRunId = nextMessageId();
    terminalBusy = true;
    els.run.disabled = true;
    if (els.format) {
      els.format.removeAttribute("data-busy");
    }
    setStatus("Checking REPL…", "busy");
    worker.postMessage({
      type: "check",
      id: activeRunId,
      files: [{ name: "repl.x", content: replCandidate }],
      entry: "repl.x",
      config: configText()
    });
    armRunTimer();
  }

  function executeTerminalCommand(line) {
    var tokens = splitCommandLine(line);
    if (!tokens.length) {
      showTerminalPrompt(true);
      return;
    }
    if (tokens[0] === "x" || tokens[0] === "xrs" || tokens[0] === "./x") {
      tokens.shift();
    }
    if (!tokens.length) {
      printTerminalHelp();
      return;
    }
    var command = tokens[0];
    var argument = tokens[1] || "";

    if (command === "help" || command === "--help" || command === "-h") {
      printTerminalHelp();
    } else if (command === "version" || command === "--version" || command === "-V") {
      writeOutput("xrs " + X_VERSION, false);
      finishTerminalCommand();
    } else if (command === "clear" || command === "cls") {
      clearOutput();
      showTerminalPrompt(true);
    } else if (command === "run") {
      terminalRun(argument);
    } else if (command === "test") {
      terminalTest(argument);
    } else if (command === "check") {
      terminalCheck(argument);
    } else if (command === "format" || command === "fmt") {
      terminalFormat(argument);
    } else if (command === "repl") {
      startTerminalRepl();
    } else if (command === "watch") {
      terminalWatch(argument);
    } else if (findProjectFile(command)) {
      terminalRun(command);
    } else {
      writeOutput("command not found", false);
      finishTerminalCommand();
    }
  }

  function submitTerminalLine() {
    var line = terminalCommand;
    terminalPromptVisible = false;
    if (outputTerminal) {
      outputTerminal.write("\r\x1b[2K" + terminalPromptText() + line + "\r\n");
    }
    terminalCommand = "";
    if (replMode) {
      handleReplLine(line);
      return;
    }
    if (!line.trim()) {
      showTerminalPrompt(true);
      return;
    }
    terminalHistory.push(line);
    if (terminalHistory.length > TERMINAL_HISTORY_LIMIT) {
      terminalHistory.shift();
    }
    terminalHistoryIndex = terminalHistory.length;
    executeTerminalCommand(line);
  }

  function handleTerminalData(data) {
    if (!outputTerminal) {
      return;
    }
    if (data === "\x03") {
      outputTerminal.write("\r\x1b[2K" + terminalPromptText() + terminalCommand + "^C\r\n");
      terminalCommand = "";
      if (replMode) {
        replPending = "";
        replCandidate = "";
        replContinuation = false;
      }
      if (terminalBusy) {
        terminalBusy = false;
        setStatus("Stopped", "error");
        spawnWorker();
      } else {
        showTerminalPrompt(true);
      }
      return;
    }
    if (terminalBusy) {
      return;
    }
    if (replMode && (data === "\x04" || data === "\x1a")) {
      outputTerminal.write("\r\x1b[2K" + terminalPromptText() + terminalCommand +
        (data === "\x04" ? "^D" : "^Z") + "\r\n");
      terminalCommand = "";
      leaveTerminalRepl();
      return;
    }
    if (data === "\r") {
      submitTerminalLine();
      return;
    }
    if (data === "\t") {
      handleTerminalTab();
      return;
    }
    if (data === "\x7f") {
      if (terminalCommand) {
        terminalCommand = terminalCommand.slice(0, -1);
        redrawTerminalLine();
      }
      return;
    }
    if (data === "\x1b[A" || data === "\x1b[B") {
      if (!terminalHistory.length) {
        return;
      }
      if (data === "\x1b[A" && terminalHistoryIndex > 0) {
        terminalHistoryIndex -= 1;
      } else if (data === "\x1b[B" && terminalHistoryIndex < terminalHistory.length) {
        terminalHistoryIndex += 1;
      }
      terminalCommand = terminalHistoryIndex < terminalHistory.length
        ? terminalHistory[terminalHistoryIndex]
        : "";
      redrawTerminalLine();
      return;
    }
    if (data === "\x0c") {
      clearOutput();
      showTerminalPrompt(true);
      return;
    }
    if (data.indexOf("\r") !== -1 || data.indexOf("\n") !== -1) {
      var parts = data.split(/\r\n|\r|\n/);
      for (var i = 0; i < parts.length; i += 1) {
        terminalCommand += parts[i];
        if (i < parts.length - 1) {
          submitTerminalLine();
        }
      }
      return;
    }
    var printable = data.replace(/[\x00-\x1f\x7f]/g, "");
    if (printable) {
      terminalCommand += printable;
      redrawTerminalLine();
    }
  }

  function currentTheme() {
    return document.documentElement.getAttribute("data-theme") === "dark"
      ? "dark"
      : "light";
  }

  function initThemeToggle() {
    var toggle = $("theme-toggle");
    if (!toggle) {
      return;
    }
    function label() {
      var dark = currentTheme() === "dark";
      toggle.textContent = dark ? "Light mode" : "Dark mode";
      setThemeOnEditor(dark ? "dark" : "light");
    }
    toggle.addEventListener("click", function () {
      var next = currentTheme() === "dark" ? "light" : "dark";
      document.documentElement.setAttribute("data-theme", next);
      try {
        localStorage.setItem("x-docs-theme", next);
      } catch (error) { /* private mode */ }
      label();
      syncTerminalThemes();
    });
    label();
  }

  /* ---------- project / multi-file ---------- */

  function activeFile() {
    return project.files[project.active] || project.files[0];
  }

  function modelUriFor(name) {
    return monaco.Uri.parse("inmemory://playground/" + name);
  }

  function getModelFor(file) {
    if (!file) {
      return null;
    }
    var existing = models[file.name];
    if (existing && !existing.isDisposed()) {
      if (existing.getValue() !== (file.content || "")) {
        // model is source of truth when attached; content updated on sync
      }
      return existing;
    }
    var model = monaco.editor.createModel(
      file.content || "",
      "x",
      modelUriFor(file.name)
    );
    models[file.name] = model;
    return model;
  }

  function disposeModelsExcept(keepNames) {
    var keep = Object.create(null);
    keepNames.forEach(function (n) { keep[n] = true; });
    Object.keys(models).forEach(function (name) {
      if (!keep[name] && models[name] && !models[name].isDisposed()) {
        models[name].dispose();
      }
      if (!keep[name]) {
        delete models[name];
      }
    });
  }

  function syncActiveFromEditor() {
    if (!editor || !project.files[project.active]) {
      return;
    }
    var model = editor.getModel();
    if (model) {
      project.files[project.active].content = model.getValue();
    }
  }

  function safeFileName(raw) {
    var base = String(raw || "").split(/[\\/]/).pop().trim();
    base = base.replace(/[^A-Za-z0-9._-]/g, "_");
    if (!base || base === "." || base === "..") {
      base = "file.x";
    }
    if (!/\.x$/i.test(base)) {
      base += ".x";
    }
    return base.slice(0, 64);
  }

  function uniqueName(preferred) {
    var name = safeFileName(preferred);
    var taken = {};
    project.files.forEach(function (f) { taken[f.name] = true; });
    if (!taken[name]) {
      return name;
    }
    var stem = name.replace(/\.x$/i, "");
    var n = 2;
    while (taken[stem + "-" + n + ".x"]) {
      n += 1;
    }
    return stem + "-" + n + ".x";
  }

  function attachActiveModel() {
    if (!editor) {
      return;
    }
    var file = activeFile();
    var model = getModelFor(file);
    if (editor.getModel() !== model) {
      suppressChange = true;
      editor.setModel(model);
      suppressChange = false;
    }
  }

  function renderFileBar() {
    var bar = els.fileBar;
    if (!bar) {
      return;
    }
    var fullscreen = $("editor-fullscreen");
    bar.textContent = "";

    var folder = document.createElement("span");
    folder.className = "file-bar-folder";
    folder.textContent = "playground/";
    bar.appendChild(folder);

    project.files.forEach(function (file, index) {
      var tab = document.createElement("button");
      tab.type = "button";
      tab.className = "file-tab" + (index === project.active ? " active" : "");
      tab.setAttribute("role", "tab");
      tab.setAttribute("aria-selected", index === project.active ? "true" : "false");
      tab.title = file.name + (index === 0 ? " (entry)" : "");
      tab.textContent = file.name;

      tab.addEventListener("click", function () {
        switchFile(index);
      });

      if (project.files.length > 1 && index !== 0) {
        var close = document.createElement("span");
        close.className = "file-close";
        close.textContent = "×";
        close.title = "Close " + file.name;
        close.addEventListener("click", function (event) {
          event.stopPropagation();
          closeFile(index);
        });
        tab.appendChild(close);
      }

      bar.appendChild(tab);
    });

    var add = document.createElement("button");
    add.type = "button";
    add.className = "file-add";
    add.textContent = "+ File";
    add.title = project.files.length >= MAX_FILES
      ? "Maximum " + MAX_FILES + " files"
      : "Add a file (max " + MAX_FILES + ")";
    add.disabled = project.files.length >= MAX_FILES;
    add.addEventListener("click", function () { addFile(); });
    bar.appendChild(add);

    // Keep the editor fullscreen control at the far right of the file bar.
    if (fullscreen) {
      bar.appendChild(fullscreen);
    }

    if (els.activeFileName) {
      els.activeFileName.textContent = activeFile().name;
    }
  }

  function switchFile(index) {
    if (index === project.active || !project.files[index]) {
      return;
    }
    syncActiveFromEditor();
    project.active = index;
    attachActiveModel();
    clearLinters();
    renderFileBar();
    if (editor) {
      editor.focus();
    }
  }

  function addFile() {
    if (project.files.length >= MAX_FILES) {
      return;
    }
    syncActiveFromEditor();
    var name = uniqueName("util.x");
    project.files.push({
      name: name,
      content: "// " + name + "\nexport string function hello() {\n    return \"hi\";\n}\n"
    });
    project.active = project.files.length - 1;
    attachActiveModel();
    renderFileBar();
    if (editor) {
      editor.focus();
    }
  }

  function closeFile(index) {
    if (index === 0 || project.files.length <= 1 || !project.files[index]) {
      return;
    }
    var removed = project.files.splice(index, 1)[0];
    if (removed && models[removed.name] && !models[removed.name].isDisposed()) {
      models[removed.name].dispose();
    }
    delete models[removed.name];
    if (project.active >= project.files.length) {
      project.active = project.files.length - 1;
    } else if (project.active === index) {
      project.active = Math.max(0, index - 1);
    }
    attachActiveModel();
    clearLinters();
    renderFileBar();
  }

  function collectFilesForRun() {
    syncActiveFromEditor();
    return project.files.map(function (file) {
      return { name: file.name, content: file.content || "" };
    });
  }

  function entryFileName() {
    var main = project.files.filter(function (f) { return f.name === DEFAULT_ENTRY; })[0];
    return (main || project.files[0]).name;
  }

  /* ---------- examples ---------- */

  function populateExamples() {
    var select = els.examples;
    if (!select || !window.X_PLAYGROUND_EXAMPLES) {
      return;
    }
    window.X_PLAYGROUND_EXAMPLES.forEach(function (example) {
      var option = document.createElement("option");
      option.value = example.id || String(select.options.length);
      option.textContent = example.label;
      select.appendChild(option);
    });
    select.addEventListener("change", function () {
      var example = window.X_PLAYGROUND_EXAMPLES[Number(select.value)];
      if (!example) {
        example = window.X_PLAYGROUND_EXAMPLES.filter(function (e) {
          return e.id === select.value;
        })[0];
      }
      if (!example) {
        return;
      }
      loadExample(example);
    });
  }

  function loadExample(example) {
    var files = Array.isArray(example.files) && example.files.length
      ? example.files.slice(0, MAX_FILES).map(function (file, i) {
          return {
            name: safeFileName(file.name || (i === 0 ? DEFAULT_ENTRY : "file-" + (i + 1) + ".x")),
            content: file.content || ""
          };
        })
      : [{ name: DEFAULT_ENTRY, content: example.code }];

    syncActiveFromEditor();
    files.forEach(function (file) {
      var model = models[file.name];
      if (model && !model.isDisposed()) {
        model.setValue(file.content || "");
      }
    });
    project = { files: files, active: 0 };
    disposeModelsExcept(files.map(function (f) { return f.name; }));
    files.forEach(function (file) {
      var model = models[file.name];
      if (model && !model.isDisposed()) {
        model.setValue(file.content || "");
      } else {
        models[file.name] = monaco.editor.createModel(
          file.content || "",
          "x",
          modelUriFor(file.name)
        );
      }
    });
    attachActiveModel();
    clearLinters();
    renderFileBar();
    if (editor) {
      editor.focus();
    }
  }

  function loadInitialCode() {
    if (window.X_PLAYGROUND_EXAMPLES && window.X_PLAYGROUND_EXAMPLES[0]) {
      loadExample(window.X_PLAYGROUND_EXAMPLES[0]);
    }
  }

  /* ---------- status / output / markers ---------- */

  // The React `Spinner` component uses an SVG (SVG has no conic gradient)
  // and builds the fading tail from `steps` stacked arcs of increasing
  // length and decreasing opacity. Reproduce it exactly here: layer m
  // (1..steps) covers tailAngle * m / steps degrees with opacity 1 / m,
  // so the combined opacity fades linearly from the opaque head to the
  // transparent tail. Whitesmoke colour, flex-centred next to the label.
  var statusSpinnerHtml = null;

  function spinnerMarkup() {
    var viewBox = 100;
    var center = viewBox / 2;
    var thickness = 10;
    var radius = center - thickness / 2;
    var circumference = 2 * Math.PI * radius;
    var tailAngle = 270;
    var steps = 48;
    var reduceMotion = false;
    try {
      reduceMotion = window.matchMedia &&
        window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    } catch (ignore) { /* no matchMedia */ }
    var arcs = [];
    for (var m = 1; m <= steps; m += 1) {
      var angle = (tailAngle * m) / steps;
      var dash = (circumference * angle) / 360;
      arcs.push(
        '<circle r="' + radius + '" fill="none" stroke="currentColor" ' +
        'stroke-width="' + thickness + '" ' +
        'stroke-dasharray="' + dash.toFixed(4) + " " + circumference.toFixed(4) + '" ' +
        'opacity="' + (1 / m).toFixed(4) + '" ' +
        'transform="rotate(' + (-angle).toFixed(3) + ')"/>'
      );
    }
    return '<span class="status-spinner" aria-hidden="true">' +
      '<svg width="18" height="18" viewBox="0 0 ' + viewBox + " " + viewBox + '" ' +
      'focusable="false" aria-hidden="true">' +
      '<circle cx="' + center + '" cy="' + center + '" r="' + radius + '" ' +
      'fill="none" stroke="currentColor" stroke-width="' + thickness + '" opacity="0.1"/>' +
      '<g><animateTransform attributeName="transform" type="rotate" ' +
      'from="0 ' + center + " " + center + '" to="360 ' + center + " " + center + '" ' +
      'dur="' + (reduceMotion ? 2 : 1) + 's" repeatCount="indefinite"/>' +
      '<g transform="translate(' + center + " " + center + ')">' +
      arcs.join("") +
      '<circle cx="' + radius + '" cy="0" r="' + thickness / 2 + '" fill="currentColor"/>' +
      "</g></g></svg></span>";
  }

  function setStatus(text, tone) {
    var status = els.status;
    if (statusSpinnerHtml === null) {
      statusSpinnerHtml = spinnerMarkup();
    }
    status.textContent = "";
    if ((tone || "idle") === "busy" && statusSpinnerHtml) {
      status.insertAdjacentHTML("beforeend", statusSpinnerHtml);
    }
    var label = document.createElement("span");
    label.id = "run-status-text";
    label.textContent = text;
    status.appendChild(label);
    status.setAttribute("data-tone", tone || "idle");
  }

  function clearLinters() {
    if (!editor) {
      return;
    }
    var model = editor.getModel();
    if (model) {
      monaco.editor.setModelMarkers(model, "x", []);
    }
  }

  function markError(error) {
    if (!error || error.line == null || !editor) {
      return;
    }
    var model = editor.getModel();
    if (!model || error.line < 1 || error.line > model.getLineCount()) {
      return;
    }
    var line = error.line;
    var lineMax = model.getLineMaxColumn(line);
    var startCol;
    var endCol; // Monaco columns are exclusive; error ends are inclusive.
    if (error.column == null) {
      startCol = 1;
      endCol = lineMax;
    } else {
      startCol = Math.max(1, error.column);
      if (error.endLine === line && typeof error.endColumn === "number" &&
          error.endColumn >= startCol) {
        endCol = Math.min(lineMax, error.endColumn + 1);
      } else {
        endCol = startCol + 1;
      }
    }
    if (endCol <= startCol) {
      endCol = startCol + 1;
    }
    monaco.editor.setModelMarkers(model, "x", [{
      startLineNumber: line,
      endLineNumber: line,
      startColumn: startCol,
      endColumn: endCol,
      message: error.message || "Error",
      severity: monaco.MarkerSeverity.Error
    }]);
  }

  function fileContentFor(name) {
    if (name === "repl.x") {
      return replSource;
    }
    var files = project.files || [];
    for (var i = 0; i < files.length; i++) {
      if (files[i].name === name) {
        return files[i].content || "";
      }
    }
    return editor && editor.getModel() ? editor.getModel().getValue() : "";
  }

  function expandTabs(text) {
    var out = "";
    for (var i = 0; i < text.length; i++) {
      if (text[i] === "\t") {
        out += " ".repeat(4 - (out.length % 4));
      } else {
        out += text[i];
      }
    }
    return out;
  }

  function ansiSafe(text) {
    return String(text).replace(/\x1b/g, "\\x1b");
  }

  function paint(code, text) {
    return "\x1b[" + code + "m" + ansiSafe(text) + "\x1b[0m";
  }

  function stripAnsi(text) {
    return String(text).replace(/\x1b\[[0-9;]*m/g, "");
  }

  function hintLinesAnsi(notes, helps, gutter) {
    var lines = [];
    var prefix = gutter ? gutter + " " : "";
    var continuation = gutter ? gutter + "   " : "  ";
    [["note", notes || [], "1;36", "36"],
     ["help", helps || [], "1;32", "32"]].forEach(
      function (pair) {
        var items = pair[1];
        var label = paint(pair[2], "= " + pair[0] + ":");
        items.forEach(function (item) {
          String(item).split("\n").forEach(function (text, index) {
            if (index === 0) {
              lines.push(text
                ? prefix + label + " " + paint(pair[3], text)
                : prefix + label);
            } else {
              lines.push(text
                ? continuation + paint(pair[3], text)
                : continuation.replace(/ +$/, ""));
            }
          });
        });
      }
    );
    return lines;
  }

  /* One rustc-style block, mirroring `render_block` in src/main.rs:
     bold-red `error` label, bold-blue `-->`/`|` gutter, bold-cyan line
     number, bold-red caret run with a red trailing message, and cyan
     `= note:` / green `= help:` follow-ups. Returns ANSI text so it can
     be written directly into the Xterm output pane. */
  function renderDiagnostic(error) {
    var name = error.file || activeFile().name;
    var sourceText = fileContentFor(error.file);
    var sourceLines = sourceText ? sourceText.split("\n") : [];
    var messageLines = String(error.message == null ? "" : error.message)
      .split("\n");
    var label = paint("1;31", "error");
    var lines = [
      messageLines[0]
        ? label + ": " + ansiSafe(messageLines[0])
        : label + ":"
    ];
    // Continuation lines indent under the label ("error" + ": ").
    var headerIndent = " ".repeat(7);
    for (var m = 1; m < messageLines.length; m++) {
      lines.push(headerIndent + ansiSafe(messageLines[m]));
    }
    var gutter = "";
    if (error.line != null) {
      gutter = " ".repeat(String(error.line).length);
      var location = name + ":" + error.line;
      if (error.column != null) {
        location += ":" + error.column;
      }
      lines.push(gutter + paint("1;34", "-->") + " " + ansiSafe(location));
    } else {
      lines.push(paint("1;34", "-->") + " " + ansiSafe(name));
    }
    if (error.line != null && error.line >= 1 &&
        error.line <= sourceLines.length) {
      var rawLine = sourceLines[error.line - 1];
      var column = Math.max(1, error.column || 1);
      // End columns are inclusive (the reference's convention); a span
      // that leaves the line collapses to one caret.
      var endInclusive = column;
      if (error.endLine === error.line && typeof error.endColumn === "number" &&
          error.endColumn >= column) {
        endInclusive = error.endColumn;
      }
      var caretStart = expandTabs(rawLine.slice(0, column - 1)).length;
      var caretLength = Math.max(
        1,
        expandTabs(rawLine.slice(column - 1, endInclusive)).length
      );
      var pipe = paint("1;34", "|");
      lines.push(gutter + " " + pipe);
      lines.push(
        paint("1;36", String(error.line)) + " " +
        pipe + " " + ansiSafe(expandTabs(rawLine))
      );
      var base = gutter + " " + pipe + " " +
        " ".repeat(caretStart);
      var caret = paint("1;31", "^".repeat(caretLength));
      var first = messageLines[0] || "";
      lines.push(
        base + caret +
        (first ? " " + paint("31", first) : "")
      );
      for (var c = 1; c < messageLines.length; c++) {
        var rest = messageLines[c];
        lines.push(rest
          ? base + "  " + paint("31", rest)
          : (base + "  ").replace(/ +$/, ""));
      }
    }
    return lines
      .concat(hintLinesAnsi(error.notes, error.helps, gutter))
      .join("\n");
  }

  function showTerminalError(text) {
    clearOutput();
    writeOutput(paint("1;31", text), false);
    terminalHasError = true;
  }

  function renderOutput(result) {
    clearOutput();
    var hadOutput = false;

    if (result.output && result.output.length) {
      writeOutput(result.output.join("\n"), false);
      hadOutput = true;
      els.output.classList.remove("output-pane-empty");
    } else if (result.ok) {
      writeOutput("(no output)", true);
      els.output.classList.add("output-pane-empty");
    } else {
      els.output.classList.remove("output-pane-empty");
    }

    clearLinters();
    if (result.errors && result.errors.length) {
      var blocks = result.errors.map(function (error) {
        if (!error.file || error.file === activeFile().name) {
          markError(error);
        }
        return renderDiagnostic(error);
      });
      terminalHasError = true;
      if (hadOutput) {
        writeOutput("\n\n", false);
      }
      writeOutput(blocks.join("\n\n"), false);
    }

    var ms = typeof result.durationMs === "number" ? result.durationMs : null;
    var strictNote = lastRunStrict ? " (strict typing)" : "";
    if (result.ok) {
      setStatus((ms != null ? "Finished in " + ms + " ms" : "Finished") + strictNote, "ok");
    } else {
      setStatus((ms != null ? "Failed in " + ms + " ms" : "Failed") + strictNote, "error");
    }
  }

  function renderCheckResult(result, name) {
    clearOutput();
    clearLinters();
    var target = name || activeFile().name;
    var errors = result && result.errors ? result.errors : [];
    var ms = result && typeof result.durationMs === "number" ? result.durationMs : null;
    if (result && result.ok) {
      writeOutput(target + ": syntax is valid", false);
      setStatus((ms != null ? "Checked in " + ms + " ms" : "Checked") + " — " + target, "ok");
      return;
    }
    terminalHasError = true;
    var blocks = errors.map(function (error) {
      if (!error.file || error.file === activeFile().name) {
        markError(error);
      }
      return renderDiagnostic(error);
    });
    if (blocks.length) {
      writeOutput(blocks.join("\n\n"), false);
    } else {
      writeOutput("Check failed.", false);
    }
    setStatus((ms != null ? "Failed in " + ms + " ms" : "Failed") + " — " + target, "error");
  }

  /* ---------- worker ---------- */

  function spawnWorker() {
    if (worker) {
      worker.terminate();
    }
    workerReady = false;
    // Cache-bust per page load: worker.js changes (config protocol,
    // C-ABI stages) must not be shadowed by a previously cached module.
    worker = new Worker(
      "playground/worker.js?v=" + String(Date.now()),
      { type: "module" }
    );
    worker.addEventListener("message", function (event) {
      var data = event.data || {};
      if (data.id === bootMessageId) {
        if (data.type === "ready") {
          workerReady = true;
          clearFatal();
          updateConfigIndicator();
          setStatus(idleStatus(), "idle");
          els.run.disabled = false;
          if (!terminalBusy) {
            showTerminalPrompt(!(outputTerminal && outputTerminal.buffer.active.length > 1));
          }
        } else if (data.type === "error") {
          setStatus("Runtime failed to load", "error");
          setFatal(
            "Could not start the WebAssembly runtime:\n" + data.message +
            "\n\nServe the repo over HTTP from the project root:\n" +
            "  python3 -m http.server 8080\n" +
            "then open http://localhost:8080/docs-site/playground.html\n\n" +
            "If docs-site/xrs.wasm is missing or stale, rebuild it with:\n" +
            "  cargo build --release --target wasm32-unknown-unknown --lib\n" +
            "  cp target/wasm32-unknown-unknown/release/x_lang.wasm docs-site/xrs.wasm"
          );
        }
        return;
      }
      if (data.id !== activeRunId) {
        return;
      }
      if (data.type === "progress") {
        setStatus(workerReady ? "Running…" : "Loading WebAssembly runtime…", "busy");
        return;
      }
      if (runTimer) {
        clearTimeout(runTimer);
        runTimer = null;
      }
      els.run.disabled = false;
      if (data.type === "result") {
        if (activeRequestKind === "format") {
          handleFormatResult(data.result);
        } else if (activeRequestKind === "check") {
          renderCheckResult(data.result, checkTarget);
        } else if (activeRequestKind === "repl-check") {
          handleReplCheckResult(data.result);
          return;
        } else {
          renderOutput(data.result);
        }
        showTerminalPrompt(false);
      } else if (data.type === "error") {
        setStatus("Runner error", "error");
        showTerminalError(data.message || String(data));
        showTerminalPrompt(false);
      }
    });
    worker.addEventListener("error", function (event) {
      setStatus("Worker error", "error");
      setFatal(event.message || "The playground worker crashed.");
      els.run.disabled = false;
      showTerminalPrompt(false);
    });
    worker.postMessage({ type: "boot" });
  }

  function nextMessageId() {
    pendingRunId += 1;
    return pendingRunId;
  }

  function armRunTimer() {
    if (runTimer) {
      clearTimeout(runTimer);
      runTimer = null;
    }
    var timedOutId = activeRunId;
    runTimer = setTimeout(function () {
      if (activeRunId !== timedOutId) {
        return;
      }
      terminalBusy = false;
      setStatus("Stopped after " + RUN_TIMEOUT_MS / 1000 + "s (possible infinite loop)", "error");
      showTerminalError(
        "Execution timed out. The program was terminated so the page stays responsive."
      );
      spawnWorker();
      els.run.disabled = false;
    }, RUN_TIMEOUT_MS);
  }

  function run(entryName) {
    if (entryName && typeof entryName !== "string") {
      entryName = null;
    }
    if (!worker) {
      spawnWorker();
    }
    if (runTimer) {
      clearTimeout(runTimer);
      runTimer = null;
    }

    activeRequestKind = "run";
    activeRunId = nextMessageId();
    terminalBusy = true;
    els.run.disabled = true;
    if (els.format) {
      els.format.removeAttribute("data-busy");
    }
    var runConfig = configText();
    lastRunStrict = configStrictEnabled(runConfig);
    var running = workerReady ? "Running…" : "Loading WebAssembly runtime…";
    setStatus(running + (lastRunStrict ? " (strict typing)" : ""), "busy");

    worker.postMessage({
      type: "run",
      id: activeRunId,
      files: collectFilesForRun(),
      entry: entryName || entryFileName(),
      config: runConfig
    });

    armRunTimer();
  }

  function handleFormatResult(result) {
    var targetName = formatTarget || activeFile().name;
    if (els.format) {
      els.format.removeAttribute("data-busy");
    }
    if (!result || result.ok === false) {
      formatTarget = null;
      formatFromTerminal = false;
      setStatus("Format failed", "error");
      showTerminalError(
        (result && result.error) || "Could not format this file."
      );
      return;
    }
    var formatted = result.source;
    if (typeof formatted === "string") {
      var model = models[targetName];
      if (targetName === activeFile().name && editor) {
        model = editor.getModel();
      }
      if (model && !model.isDisposed()) {
        suppressChange = true;
        var pos = targetName === activeFile().name && editor
          ? editor.getPosition()
          : null;
        model.setValue(formatted);
        if (pos && editor) {
          editor.setPosition({
            lineNumber: Math.min(pos.lineNumber, model.getLineCount()),
            column: 1
          });
        }
        suppressChange = false;
      }
      var file = findProjectFile(targetName);
      if (file) {
        file.content = formatted;
      }
      if (targetName === activeFile().name) {
        syncActiveFromEditor();
      }
      setStatus("Formatted " + targetName, "ok");
      if (terminalHasError) {
        clearOutput();
      }
      if (formatFromTerminal) {
        writeOutput("Formatted " + targetName, false);
      }
    }
    formatTarget = null;
    formatFromTerminal = false;
  }

  function formatFile(name, fromTerminal) {
    var file = findProjectFile(name);
    if (!file) {
      terminalError("x: cannot read '" + name + "': no such file");
      return;
    }
    if (!worker || !workerReady) {
      formatFromTerminal = false;
      setStatus("Runtime still loading…", "busy");
      writeOutput("Runtime still loading; try again.", false);
      finishTerminalCommand();
      return;
    }
    formatFromTerminal = !!fromTerminal;
    syncActiveFromEditor();
    formatTarget = file.name;
    activeRequestKind = "format";
    activeRunId = nextMessageId();
    terminalBusy = true;
    if (els.format) {
      els.format.setAttribute("data-busy", "1");
    }
    setStatus("Formatting " + file.name + "…", "busy");
    worker.postMessage({
      type: "format",
      id: activeRunId,
      source: contentForProjectFile(file),
      name: file.name
    });
    armRunTimer();
  }

  function formatActive() {
    formatFile(activeFile().name, false);
  }

  /* ---------- help / keyboard shortcuts modal ---------- */

  function initHelpModal() {
    var toggle = $("help-toggle");
    var modal = $("help-modal");
    var dialog = $("help-dialog");
    var closeBtn = $("help-close");
    if (!toggle || !modal) {
      return;
    }
    function setOpen(open) {
      modal.hidden = !open;
      if (open) {
        if (dialog) {
          dialog.focus();
        }
      } else {
        toggle.focus();
      }
    }
    toggle.addEventListener("click", function () {
      setOpen(modal.hidden);
    });
    if (closeBtn) {
      closeBtn.addEventListener("click", function () {
        setOpen(false);
      });
    }
    modal.addEventListener("mousedown", function (event) {
      if (event.target === modal) {
        setOpen(false);
      }
    });
    document.addEventListener("keydown", function (event) {
      if (event.key === "Escape" && !modal.hidden) {
        event.preventDefault();
        setOpen(false);
      }
    });
  }

  /* ---------- x.playground.toml modal ---------- */

  // The dialog edits the full x.playground.toml document as plain text:
  // what is in the textarea when Save is pressed travels to the worker as
  // the run's config string (parsed there by `config_from_str`, the same
  // loader `x run` uses) and persists for future sessions. Cancel (also
  // Esc / backdrop click / ×) reverts to the last saved document. Seed
  // with the one feature key the playground exposes today; the
  // interpreter defaults cover everything else.
  var CONFIG_STORAGE_KEY = "x-playground-config";
  var CONFIG_SEED = "[features]\nstrict_typing = false\n";

  // Preconfigured documents behind the modal's Preset picker.
  var CONFIG_PRESETS = {
    "default": CONFIG_SEED,
    "strict": "[features]\nstrict_typing = true\n",
    "gates": [
      "[features]",
      "strict_typing = false",
      "spread = false",
      "switch = false",
      "pattern_matching = false",
      "classes = false",
      "arrow_functions = false",
      ""
    ].join("\n")
  };

  function configText() {
    var editor = $("config-editor");
    return editor ? editor.value : CONFIG_SEED;
  }

  // True when the `[features]` table sets `strict_typing = true`. Parsed
  // line-by-line (rather than a loose regex) so the key only counts inside
  // `[features]`, not under another table or in a comment.
  function configStrictEnabled(text) {
    var inFeatures = false;
    var lines = String(text || "").split(/\r?\n/);
    for (var i = 0; i < lines.length; i += 1) {
      var line = lines[i].trim();
      if (!line || line.charAt(0) === "#") {
        continue;
      }
      var section = line.match(/^\[([^\]]+)\]/);
      if (section) {
        inFeatures = section[1].trim() === "features";
        continue;
      }
      if (!inFeatures) {
        continue;
      }
      var key = line.match(/^strict_typing\s*=\s*(true|false)\b/);
      if (key) {
        return key[1] === "true";
      }
    }
    return false;
  }

  function updateConfigIndicator() {
    var strict = configStrictEnabled(configText());
    var toggle = $("config-toggle");
    if (toggle) {
      toggle.setAttribute("data-strict", strict ? "true" : "false");
      toggle.title = strict
        ? "Config — strict typing is ON for the next Run"
        : "Edit x.playground.toml — applied to the next Run";
    }
    var badge = $("config-strict-badge");
    if (badge) {
      badge.hidden = !strict;
    }
  }

  function idleStatus() {
    return configStrictEnabled(configText())
      ? "Ready — strict typing on — press Run (Ctrl+Enter)"
      : "Ready — press Run (Ctrl+Enter)";
  }

  function saveConfigState() {
    try {
      localStorage.setItem(CONFIG_STORAGE_KEY, configText());
    } catch (ignore) { /* private mode etc. */ }
  }

  function loadConfigState() {
    try {
      var raw = localStorage.getItem(CONFIG_STORAGE_KEY);
      if (!raw) {
        return null;
      }
      // Migrate the pre-textarea checkbox state (a JSON blob) to the
      // minimal document, keeping only the feature the panel still owns.
      if (raw.charAt(0) === "{") {
        var legacy = JSON.parse(raw);
        var strictOn = !!(legacy.features && legacy.features.strict_typing);
        return "[features]\nstrict_typing = " + (strictOn ? "true" : "false") + "\n";
      }
      return raw;
    } catch (ignore) {
      return null;
    }
  }

  /* ---------- pane fullscreen ---------- */

  function setFullscreenMode(mode, persist) {
    if (mode !== "editor" && mode !== "output") {
      mode = "";
    }
    fullscreenMode = mode;
    document.body.classList.toggle("playground-fullscreen-editor", mode === "editor");
    document.body.classList.toggle("playground-fullscreen-output", mode === "output");

    function sync(button, own) {
      if (!button) {
        return;
      }
      var active = mode === own;
      button.setAttribute("aria-pressed", active ? "true" : "false");
      button.title = active ? "Restore " + own + " pane" : "Full screen " + own;
      button.setAttribute("aria-label", button.title);
    }

    sync($("editor-fullscreen"), "editor");
    sync($("output-fullscreen"), "output");

    if (persist) {
      try {
        if (mode) {
          localStorage.setItem(FULLSCREEN_STORAGE_KEY, mode);
        } else {
          localStorage.removeItem(FULLSCREEN_STORAGE_KEY);
        }
      } catch (ignore) { /* private mode */ }
    }

    requestAnimationFrame(function () {
      if (editor) {
        editor.layout();
      }
      window.dispatchEvent(new Event("resize"));
    });
  }

  function initFullscreen() {
    var editorButton = $("editor-fullscreen");
    var outputButton = $("output-fullscreen");
    if (editorButton) {
      editorButton.addEventListener("click", function () {
        setFullscreenMode(fullscreenMode === "editor" ? "" : "editor", true);
      });
    }
    if (outputButton) {
      outputButton.addEventListener("click", function () {
        setFullscreenMode(fullscreenMode === "output" ? "" : "output", true);
      });
    }
    document.addEventListener("keydown", function (event) {
      if (event.key === "Escape" && fullscreenMode) {
        setFullscreenMode("", true);
      }
    });
    try {
      var saved = localStorage.getItem(FULLSCREEN_STORAGE_KEY);
      if (saved === "editor" || saved === "output") {
        setFullscreenMode(saved, false);
      }
    } catch (ignore) { /* private mode */ }
  }

  function initViewportGate() {
    var gate = $("viewport-gate");
    var button = $("viewport-continue");
    if (!gate || !button) {
      return;
    }
    function dismissed() {
      try {
        return sessionStorage.getItem("x-playground-wide-ok") === "1";
      } catch (error) {
        return false;
      }
    }
    function apply() {
      gate.hidden = dismissed() || window.innerWidth >= 820;
    }
    button.addEventListener("click", function () {
      try {
        sessionStorage.setItem("x-playground-wide-ok", "1");
      } catch (error) { /* ignore */ }
      gate.hidden = true;
    });
    window.addEventListener("resize", apply);
    apply();
  }

  function initConfigPanel() {
    var toggle = $("config-toggle");
    var modal = $("config-modal");
    var editor = $("config-editor");
    var preset = $("config-preset");
    if (!toggle || !modal || !editor) {
      return;
    }
    editor.value = loadConfigState() || CONFIG_SEED;
    updateConfigIndicator();

    function setOpen(open) {
      modal.hidden = !open;
      if (open) {
        updateConfigIndicator();
        editor.focus();
      }
    }

    // Cancel = revert the textarea to the last saved document (Save /
    // Save & Run are the only things that persist, so unsaved edits never
    // leak into a Run that happens after the dialog is dismissed).
    function close(revert) {
      if (revert) {
        editor.value = loadConfigState() || CONFIG_SEED;
      }
      setOpen(false);
      toggle.focus();
    }

    function savedStatus() {
      return configStrictEnabled(configText())
        ? "Config saved — strict typing on. Press Run (Ctrl+Enter)."
        : "Config saved — press Run (Ctrl+Enter).";
    }

    toggle.addEventListener("click", function () {
      setOpen(modal.hidden);
    });
    editor.addEventListener("input", updateConfigIndicator);
    var closeBtn = $("config-close");
    if (closeBtn) {
      closeBtn.addEventListener("click", function () {
        close(true);
      });
    }
    var cancelBtn = $("config-cancel");
    if (cancelBtn) {
      cancelBtn.addEventListener("click", function () {
        close(true);
      });
    }
    var saveBtn = $("config-save");
    if (saveBtn) {
      saveBtn.addEventListener("click", function () {
        saveConfigState();
        close(false);
        updateConfigIndicator();
        setStatus(savedStatus(), "idle");
      });
    }
    // Applying and running in one step removes the common "did Save take
    // effect?" doubt: the strict errors (if any) appear immediately.
    var applyRunBtn = $("config-apply-run");
    if (applyRunBtn) {
      applyRunBtn.addEventListener("click", function () {
        saveConfigState();
        close(false);
        updateConfigIndicator();
        run();
      });
    }
    // Clicking the backdrop (the modal root itself, not the dialog)
    // cancels, like a conventional dialog.
    modal.addEventListener("mousedown", function (event) {
      if (event.target === modal) {
        close(true);
      }
    });
    document.addEventListener("keydown", function (event) {
      if (event.key === "Escape" && !modal.hidden) {
        close(true);
      }
    });
    if (preset) {
      preset.addEventListener("change", function () {
        var text = CONFIG_PRESETS[preset.value];
        if (text) {
          editor.value = text;
        }
        // Reset so the same preset can be re-applied; the textarea
        // shows what was loaded and Cancel still reverts everything.
        preset.value = "";
        updateConfigIndicator();
        editor.focus();
      });
    }
  }

  /* ---------- splitter ---------- */

  function initSplitter() {
    var splitter = $("splitter");
    var main = $("playground-main");
    if (!splitter || !main) {
      return;
    }

    var dragging = false;

    function applyFromClientX(clientX) {
      var rect = main.getBoundingClientRect();
      var min = 200;
      var max = rect.width - min - 8;
      var x = clientX - rect.left;
      x = Math.max(min, Math.min(max, x));
      var pct = (x / rect.width) * 100;
      main.style.gridTemplateColumns = pct + "% 8px 1fr";
      try {
        localStorage.setItem("x-playground-split", String(Math.round(pct * 10) / 10));
      } catch (error) { /* ignore */ }
    }

    splitter.addEventListener("mousedown", function (event) {
      dragging = true;
      event.preventDefault();
      document.body.classList.add("splitter-dragging");
    });

    window.addEventListener("mousemove", function (event) {
      if (!dragging) {
        return;
      }
      applyFromClientX(event.clientX);
    });

    window.addEventListener("mouseup", function () {
      if (!dragging) {
        return;
      }
      dragging = false;
      document.body.classList.remove("splitter-dragging");
    });

    try {
      var saved = Number(localStorage.getItem("x-playground-split"));
      if (saved >= 15 && saved <= 85) {
        main.style.gridTemplateColumns = saved + "% 8px 1fr";
      }
    } catch (error) { /* ignore */ }
  }

  /* ---------- completions ---------- */

  function catalog() {
    return window.X_COMPLETIONS || {
      types: [], keywords: [], builtins: [], classes: [], snippets: [], members: {}
    };
  }

  function prefixFilter(items, word) {
    if (!word) {
      return items.slice();
    }
    var lowered = word.toLowerCase();
    var starts = [];
    var contains = [];
    items.forEach(function (item) {
      var name = item.displayText || item.text;
      var lowerName = name.toLowerCase();
      if (lowerName.indexOf(lowered) === 0) {
        starts.push(item);
      } else if (lowerName.indexOf(lowered) !== -1) {
        contains.push(item);
      }
    });
    return starts.concat(contains);
  }

  function dottedChain(linePrefix) {
    var chain = [];
    var re = /([A-Za-z_][A-Za-z0-9_]*)\s*\.\s*$/;
    // Drop the member/identifier currently being typed so `Math.Inf`
    // still resolves the receiver chain `Math`; otherwise only complete
    // `Math.` chains would use Math members and partial members would fall
    // back to the global `*` list.
    var cursor = linePrefix.replace(/[A-Za-z_][A-Za-z0-9_]*\s*$/, "");
    while (true) {
      var match = cursor.match(re);
      if (!match) {
        break;
      }
      chain.unshift(match[1]);
      cursor = cursor.slice(0, match.index);
    }
    return chain;
  }

  function inTypePosition(before) {
    return /(^|[^\w.])(let|const|var)\s+[A-Za-z_][A-Za-z0-9_]*\s*:\s*[A-Za-z_]*$/.test(before) ||
      /(^|[^\w.])(integer|int|float|string|boolean|any|void|var)\s+[A-Za-z_][A-Za-z0-9_]*\s+([A-Za-z_][A-Za-z0-9_]*)\s*[=(,;]*\s*$/.test(before) ||
      /function\s+[A-Za-z_][A-Za-z0-9_]*\s*\([^)]*\)\s*:\s*[A-Za-z_]*$/.test(before) ||
      /(^|[^\w.])(class|interface|extends|implements)\s+[A-Za-z_]*$/.test(before) ||
      // parameter / field annotations: `f(a: Gen` , `f(x, other: Par`
      /\([^()]*[A-Za-z_][A-Za-z0-9_]*\s*:\s*[A-Za-z_]*$/.test(before);
  }

  function splitTopLevel(text, separator) {
    var parts = [];
    var depth = 0;
    var start = 0;
    for (var i = 0; i < text.length; i += 1) {
      var ch = text[i];
      if (ch === "<" || ch === "(" || ch === "[" || ch === "{") {
        depth += 1;
      } else if (ch === ">" || ch === ")" || ch === "]" || ch === "}") {
        depth -= 1;
      } else if (ch === separator && depth === 0) {
        parts.push(text.slice(start, i));
        start = i + 1;
      }
    }
    parts.push(text.slice(start));
    return parts;
  }

  // Resolve an annotation such as `UserDetails`, `Object<UserDetails>`, or a
  // simple `type Participants = Object<integer, Participant>` alias to the
  // interface/class members an object literal should provide.
  function shapeForType(typeText, decls, depth) {
    if (!typeText || depth > 4) {
      return null;
    }
    var text = typeText.trim().replace(/^export\s+/, "");
    var alias = decls.typeAliases && decls.typeAliases[text];
    if (alias) {
      return shapeForType(alias, decls, depth + 1);
    }
    var generic = /^[Oo]bject\s*<([\s\S]*)>$/.exec(text);
    if (generic) {
      var args = splitTopLevel(generic[1], ",").map(function (part) {
        return part.trim();
      }).filter(Boolean);
      if (args.length === 1) {
        // `Object<T>` is the single-object form: complete the shape of T.
        return shapeForType(args[0], decls, depth + 1);
      }
      var valueType = args.length > 1 ? args[1] : args[0];
      var valueShape = shapeForType(valueType, decls, depth + 1);
      if (!valueShape) {
        return null;
      }
      return {
        kind: "map",
        members: [],
        memberTypes: {},
        valueType: valueType,
        valueShape: valueShape
      };
    }
    var owner = decls.typeMembers[text];
    if (owner && owner.members) {
      return {
        kind: owner.kind,
        members: owner.members,
        memberTypes: owner.memberTypes || {}
      };
    }
    return null;
  }

  function lastFunctionReturnType(before) {
    var re = /(?:^|\n)\s*([A-Za-z_][A-Za-z0-9_<>,|.\[\] ]*?)\s+function\s+[A-Za-z_]\w*\s*\([^)]*\)/g;
    var match;
    var last = null;
    while ((match = re.exec(before)) !== null) {
      last = match[1].trim().replace(
        /^(?:export|public|private|protected|static|final|abstract|virtual|override|async)\s+/,
        ""
      );
    }
    if (!last || isCatalogKeyword(last)) {
      return null;
    }
    return last;
  }

  function objectLiteralTarget(before, decls) {
    var ret = /return\s*\{[^}]*$/.exec(before);
    if (ret) {
      var returnType = lastFunctionReturnType(before);
      var returnShape = shapeForType(returnType, decls, 0);
      if (returnShape) {
        return {
          shape: returnShape,
          open: before.lastIndexOf("{"),
          topOpen: ret.index + ret[0].indexOf("{")
        };
      }
    }
    var typed = /(?:let|const|var)\s+([A-Za-z_]\w*)\s*:\s*([A-Za-z_][A-Za-z0-9_<>,|.\[\] ]*?)\s*=\s*\{[^}]*$/.exec(before);
    if (typed) {
      var typedShape = shapeForType(typed[2], decls, 0);
      if (typedShape) {
        return {
          shape: typedShape,
          open: before.lastIndexOf("{"),
          topOpen: typed.index + typed[0].indexOf("{")
        };
      }
    }
    var declared = /(?:let|const|var)\s+([A-Za-z_][A-Za-z0-9_<>,|.\[\] ]*?)\s+([A-Za-z_]\w*)\s*=\s*\{[^}]*$/.exec(before);
    if (declared) {
      var declaredShape = shapeForType(declared[1], decls, 0);
      if (declaredShape) {
        return {
          shape: declaredShape,
          open: before.lastIndexOf("{"),
          topOpen: declared.index + declared[0].indexOf("{")
        };
      }
    }
    return null;
  }

  function objectLiteralContext(before, decls) {
    var target = objectLiteralTarget(before, decls);
    if (!target || target.open < 0) {
      return null;
    }
    var segment = before.slice(target.open + 1);
    var shape = target.shape;
    if (shape.kind === "map") {
      shape = shape.valueShape;
    }
    if (target.open !== target.topOpen) {
      var parentKey = /([A-Za-z_]\w*)\s*:\s*$/.exec(before.slice(0, target.open));
      if (shape.kind === "map") {
        shape = shape.valueShape;
      } else if (parentKey) {
        shape = shapeForType(shape.memberTypes[parentKey[1]], decls, 0) || shape;
      }
    }
    var used = {};
    var keyRe = /(?:^|,)\s*([A-Za-z_]\w*)\s*:/g;
    var match;
    while ((match = keyRe.exec(segment)) !== null) {
      used[match[1]] = true;
    }
    var valueMatch = /(?:^|,)\s*([A-Za-z_]\w*)\s*:\s*([A-Za-z_]\w*)?\s*$/.exec(segment);
    if (valueMatch) {
      return {
        kind: "value",
        key: valueMatch[1],
        fieldType: shape.kind === "map"
          ? shape.valueType
          : shape.memberTypes[valueMatch[1]],
        shape: shape
      };
    }
    if (shape.kind === "map") {
      return null;
    }
    return { kind: "key", used: used, shape: shape };
  }

  function enumValueItems(typeName, decls) {
    var owner = decls.typeMembers && decls.typeMembers[typeName];
    if (!owner || owner.kind !== "enum" || !owner.members) {
      return null;
    }
    return owner.members.map(function (member) {
      return {
        text: typeName + "." + member,
        type: "enumMember",
        detail: "enum member"
      };
    });
  }

  function insideInterfaceBody(before) {
    return /\binterface\s+[A-Za-z_]\w*[^{]*\{[^}]*$/.test(before);
  }

  function inInterfaceTypePosition(linePrefix, before) {
    if (!insideInterfaceBody(before)) {
      return false;
    }
    var rest = linePrefix.replace(/^\s+/, "");
    return /^[A-Za-z_]\w*\s*:\s*[A-Za-z_]*$/.test(rest) ||
      /^[A-Za-z_]\w*\s+[A-Za-z_]*$/.test(rest) ||
      /^[A-Za-z_]*$/.test(rest);
  }

  function normalizeTypeName(typeText) {
    if (!typeText) {
      return typeText;
    }
    var text = String(typeText).trim();
    var lower = text.toLowerCase();
    var primitives = {
      string: "string",
      str: "string",
      integer: "integer",
      int: "integer",
      float: "float",
      number: "number",
      boolean: "boolean",
      bool: "boolean",
      any: "any",
      void: "void"
    };
    if (primitives[lower]) {
      return primitives[lower];
    }
    if (/^object\s*</.test(text)) {
      return "object";
    }
    return text;
  }

  function inferVarType(content, name) {
    if (!name) {
      return null;
    }
    var members = catalog().members;
    var declared = new RegExp(
      "(?:let|const|var)\\s+" + name + "\\s*:\\s*([A-Za-z_][A-Za-z0-9_]*)"
    ).exec(content);
    if (declared && declared[1]) {
      return normalizeTypeName(declared[1]);
    }
    var spaced = new RegExp(
      "(?:let|const|var)\\s+(object\\s*<[^>]+>|[A-Za-z_][A-Za-z0-9_]*)" +
        "\\s+" + name + "\\b"
    ).exec(content);
    if (spaced && spaced[1]) {
      return /^object\b/.test(spaced[1]) ? "object" : normalizeTypeName(spaced[1]);
    }
    var typed = new RegExp(
      "\\b(integer|int|float|string|boolean|any|void)\\s+" + name + "\\b"
    ).exec(content);
    if (typed) {
      return normalizeTypeName(typed[1]);
    }
    var init = new RegExp(
      "(?:let|const|var)\\s+" + name + "\\s*=\\s*([^;\\n]+)"
    ).exec(content);
    if (init) {
      var rhs = init[1].trim();
      var awaited = /^await\s+([\s\S]+)$/.exec(rhs);
      if (awaited) {
        rhs = awaited[1].trim();
      }
      if (/^["'`]/.test(rhs)) {
        return "string";
      }
      if (/^-?\d+(\.\d+)?\b/.test(rhs)) {
        return "number";
      }
      if (/^(true|false)\b/.test(rhs)) {
        return "boolean";
      }
      if (/^\[/.test(rhs)) {
        return "Array";
      }
      if (/^\{/.test(rhs)) {
        return "object";
      }
      var newCall = /^new\s+([A-Za-z_][A-Za-z0-9_]*)/.exec(rhs);
      if (newCall) {
        return normalizeTypeName(newCall[1]);
      }
      var enumRef = /^([A-Za-z_][A-Za-z0-9_]*)\.[A-Za-z_]/.exec(rhs);
      if (enumRef) {
        return normalizeTypeName(enumRef[1]);
      }
      var call = /^([A-Za-z_][A-Za-z0-9_]*)\s*\(/.exec(rhs);
      if (call) {
        var decls = collectDeclarations(content);
        var fn = decls.functionReturns && decls.functionReturns[call[1]];
        if (fn) {
          if (fn.isAsync && !awaited) {
            return "Promise";
          }
          if (fn.type) {
            return normalizeTypeName(fn.type);
          }
        }
        return "function";
      }
    }
    return null;
  }

  // Top-level keys of the object literal bound to `name`, so `name.`
  // offers what the literal actually holds.
  function objectLiteralKeys(content, name) {
    var init = new RegExp(
      "(?:let|const|var)\\s+(?:[A-Za-z_][A-Za-z0-9_]*" +
        "(?:\\s*<[^>]*>)?(?:\\[\\])?\\s+)?" + name + "\\s*=\\s*\\{"
    ).exec(content);
    if (!init) {
      return [];
    }
    var start = init.index + init[0].length;
    var depth = 1;
    var i = start;
    while (i < content.length && depth > 0) {
      if (content[i] === "{") {
        depth += 1;
      } else if (content[i] === "}") {
        depth -= 1;
      }
      i += 1;
    }
    var body = content.slice(start, i - 1);
    var keys = [];
    var seen = {};
    var d = 0;
    var j = 0;
    while (j < body.length) {
      var ch = body[j];
      if (ch === "{" || ch === "[") {
        d += 1;
        j += 1;
        continue;
      }
      if (ch === "}" || ch === "]") {
        d -= 1;
        j += 1;
        continue;
      }
      if (ch === '"' || ch === "'" || ch === "`") {
        var quote = ch;
        var stringStart = j;
        j += 1;
        while (j < body.length && body[j] !== quote) {
          if (body[j] === "\\") {
            j += 1;
          }
          j += 1;
        }
        j += 1;
        if (d === 0 && body[j] === ":") {
          var quotedKey = body.slice(stringStart + 1, j - 1);
          if (!seen[quotedKey]) {
            seen[quotedKey] = true;
            keys.push(quotedKey);
          }
          j += 1;
        }
        continue;
      }
      if (d === 0) {
        var keyMatch = /^\s*(?:([A-Za-z_][A-Za-z0-9_]*)|(\d+))\s*:/.exec(
          body.slice(j)
        );
        if (keyMatch) {
          var key = keyMatch[1] || keyMatch[2];
          if (!seen[key]) {
            seen[key] = true;
            keys.push(key);
          }
          j += keyMatch[0].length;
          continue;
        }
      }
      j += 1;
    }
    return keys;
  }

  // `let { | } = person;` / `({ | } = person);` — suggest the fields or
  // object-literal keys of the binding on the right of the pattern.
  function destructuringCompletions(linePrefix, line, content) {
    var brace = linePrefix.lastIndexOf("{");
    if (brace < 0 || linePrefix.slice(brace + 1).indexOf("}") !== -1) {
      return null;
    }
    var before = linePrefix.slice(0, brace).replace(/\s+$/, "");
    var keyword = /(?:^|\s)(?:let|const|var)$/.test(before);
    if (!keyword && !/[,(]\s*$/.test(before)) {
      return null;
    }
    var rest = line.slice(linePrefix.length).replace(/^\s+/, "");
    rest = rest.replace(/^}\s*/, "").replace(/^\)\s*/, "").replace(/^=\s*/, "");
    var target = /^([A-Za-z_][A-Za-z0-9_]*(?:\.[A-Za-z_][A-Za-z0-9_]*)*)/.exec(rest);
    if (!target) {
      return null;
    }
    var used = {};
    linePrefix.slice(brace + 1).split(",").forEach(function (piece) {
      var name = /^\s*([A-Za-z_][A-Za-z0-9_]*)/.exec(piece);
      if (name && piece.indexOf("...") === -1) {
        used[name[1]] = true;
      }
    });
    var all = allProjectContent();
    var root = target[1].split(".")[0];
    var inferred = inferVarType(all, root);
    var keys = objectLiteralKeys(all, root);
    if (!keys.length && inferred && inferred !== "object") {
      var decls = collectDeclarations(all);
      var owner = decls.typeMembers[inferred];
      if (owner && owner.members) {
        keys = owner.members;
      }
    }
    var seen = {};
    var items = [];
    keys.forEach(function (key) {
      if (!key || used[key] || seen[key]) {
        return;
      }
      seen[key] = true;
      items.push({ text: key, type: "property", detail: "field" });
    });
    return items.length ? items : null;
  }

  // All open playground files, so a type imported from another tab
  // still completes after `.`.
  function allProjectContent() {
    var parts = [];
    Object.keys(models).forEach(function (name) {
      var model = models[name];
      if (model && !model.isDisposed()) {
        parts.push(model.getValue());
      }
    });
    return parts.join("\n");
  }

  // `import util.` / `import util.Ns.` completions: exported top-level
  // declarations of another open playground file, its `*` wildcard, or
  // the members of one of its exported namespaces.
  function exportedDeclItems(content, nsName, fileName) {
    var items = [];
    var seen = {};
    var lines = content
      .replace(/\/\*[\s\S]*?\*\//g, function (block) {
        return block.replace(/[^\n]/g, " ");
      })
      .replace(/\/\/[^\n]*/g, "")
      .split("\n");
    var depth = 0;
    var inNs = false;
    var nsEntryDepth = -1;

    function add(name, kind) {
      if (!name || seen[name] || isCatalogKeyword(name)) {
        return;
      }
      seen[name] = true;
      items.push({
        text: name,
        type: kind,
        detail: nsName
          ? "exported from " + fileName + "." + nsName
          : "exported from " + fileName
      });
    }

    function classify(text) {
      var m;
      text = text.replace(
        /^(?:public|private|protected|static|virtual|final|abstract)\s+/g,
        ""
      );
      if ((m = /^(enum|interface|class|namespace)\s+([A-Za-z_]\w*)/.exec(text))) {
        return {
          name: m[2],
          kind: m[1] === "class" ? "class" :
            m[1] === "namespace" ? "namespace" : "type"
        };
      }
      if ((m = /^type\s+([A-Za-z_]\w*)\s*=/.exec(text))) {
        return { name: m[1], kind: "type" };
      }
      if ((m = /^(?:[A-Za-z_]\w*(?:\[\])?\??\s+)?function\s+([A-Za-z_]\w*)/.exec(text))) {
        return { name: m[1], kind: "method" };
      }
      if ((m = /^(?:integer|int|float|string|boolean|any|void|var)\s+([A-Za-z_]\w*)\s*\(/.exec(text))) {
        return { name: m[1], kind: "method" };
      }
      if ((m = /^(?:let|const|var)\s+([A-Za-z_]\w*)/.exec(text))) {
        return { name: m[1], kind: "variable" };
      }
      return null;
    }

    lines.forEach(function (line) {
      var text = line.trim();
      var opens = (text.match(/\{/g) || []).length;
      var closes = (text.match(/\}/g) || []).length;

      if (!inNs) {
        if (depth === 0) {
          if (nsName) {
            var nsMatch = /^export\s+namespace\s+([A-Za-z_]\w*)\s*\{/.exec(text);
            if (nsMatch && nsMatch[1] === nsName) {
              inNs = true;
              nsEntryDepth = depth;
            }
          } else {
            var declMatch = /^export\s+(.*)$/.exec(text);
            if (declMatch) {
              var decl = classify(declMatch[1]);
              if (decl) {
                add(decl.name, decl.kind);
              }
            }
          }
        }
      } else if (depth === nsEntryDepth + 1) {
        var inner = classify(text.replace(/^export\s+/, ""));
        if (inner) {
          add(inner.name, inner.kind);
        }
      }

      depth += opens - closes;
      if (inNs && depth <= nsEntryDepth) {
        inNs = false;
        nsEntryDepth = -1;
      }
    });

    return items;
  }

  /* Importable standard-library paths offered inside `import System.…`.
     `System.io.FileSystem` is absent: the playground runs the wasm build,
     where the FileSystem namespace is compiled out. */
  var SYSTEM_IMPORT_PATHS = [
    "System.io",
    "System.utils",
    "System.process",
    "System.concurrent",
    "System.io.Console",
    "System.io.Network",
    "System.io.Network.http",
    "System.utils.Math",
    "System.utils.JSON",
    "System.utils.Collections",
    "System.concurrent.Async",
    "System.concurrent.Lock",
    "System.concurrent.Thread"
  ];

  function importCompletions(pathSoFar, model) {
    var parts = pathSoFar.split(".");
    var partial = parts[parts.length - 1];
    var items = [];
    var activeName = null;

    Object.keys(models).forEach(function (name) {
      if (models[name] === model) {
        activeName = name;
      }
    });

    if (parts.length === 1) {
      Object.keys(models).forEach(function (name) {
        var candidate = models[name];
        if (!candidate || candidate.isDisposed() || name === activeName) {
          return;
        }
        items.push({
          text: name.replace(/\.x$/, ""),
          type: "namespace",
          detail: "playground file " + name,
          sortText: "0" + name
        });
      });
      items.push({
        text: "System",
        type: "namespace",
        detail: "standard library root",
        sortText: "1System"
      });
    } else {
      var head = parts[0];
      if (head === "System") {
        // `import System.` / `import System.utils.M…` — one static segment
        // per completed depth, matching the typed prefix exactly.
        var typed = parts.slice(1, parts.length - 1);
        var depth = typed.length + 1;
        var picked = {};
        var order = [];
        SYSTEM_IMPORT_PATHS.forEach(function (candidatePath) {
          var segs = candidatePath.split(".").slice(1);
          if (segs.length < depth) {
            return;
          }
          if (segs.slice(0, depth - 1).join("\u0000") !== typed.join("\u0000")) {
            return;
          }
          var seg = segs[depth - 1];
          if (picked[seg]) {
            return;
          }
          picked[seg] = candidatePath;
          order.push(seg);
        });
        items = order.map(function (seg) {
          return {
            text: seg,
            type: "namespace",
            detail: "import " + picked[seg],
            sortText: "1" + seg
          };
        });
        return prefixFilter(dedupeItems(items), partial);
      }
      var targetName = null;
      Object.keys(models).forEach(function (name) {
        if (
          name !== activeName &&
          name.replace(/\.x$/, "") === head &&
          models[name] &&
          !models[name].isDisposed()
        ) {
          targetName = name;
        }
      });
      if (targetName) {
        var content = models[targetName].getValue();
        if (parts.length === 2) {
          items = exportedDeclItems(content, null, targetName);
          items.push({
            text: "*",
            type: "namespace",
            detail: "wildcard import from " + targetName,
            sortText: "~~~"
          });
        } else if (parts.length === 3) {
          items = exportedDeclItems(content, parts[1], targetName);
        }
      }
    }

    return prefixFilter(dedupeItems(items), partial);
  }

  function memberItemsFor(chain, content) {
    var members = catalog().members;
    var items = [];
    var seen = {};

    function addAll(list) {
      (list || []).forEach(function (item) {
        if (!item || !item.text || seen[item.text]) {
          return;
        }
        seen[item.text] = true;
        items.push(item);
      });
    }

    if (!chain.length) {
      addAll(members["*"]);
      return items;
    }

    var head = chain[0];
    var second = chain[1];

    if (head === "System") {
      if (!second) {
        addAll(members.System);
        return items;
      }
      // Dotted catalog key first (`System.utils.` → `utils`), then the
      // last segment alone (`System.io.Console.` → `Console`), then the
      // second segment, then the shared members.
      var sysKey = chain.slice(1).join(".");
      if (members[sysKey]) {
        addAll(members[sysKey]);
        return items;
      }
      var lastPart = chain[chain.length - 1];
      if (members[lastPart]) {
        addAll(members[lastPart]);
        addAll(members["*"]);
        return items;
      }
      if (members[second]) {
        addAll(members[second]);
        addAll(members["*"]);
        return items;
      }
      addAll(members["*"]);
      return items;
    }

    var all = allProjectContent();
    var decls = collectDeclarations(all);
    // `import util.MyNamespace as My` — `My.` behaves like `MyNamespace.`.
    var lookup = head;
    var aliasMatch = new RegExp(
      "\\bimport\\s+([A-Za-z_][A-Za-z0-9_.]*)\\s+as\\s+" + head + "\\b"
    ).exec(all);
    if (aliasMatch) {
      var aliasParts = aliasMatch[1].split(".");
      lookup = aliasParts[aliasParts.length - 1];
    }

    if (!second) {
      var own = decls.typeMembers[lookup];
      if (own && own.members.length) {
        own.members.forEach(function (memberName) {
          addAll([{
            text: memberName,
            type: "property",
            detail: own.kind === "enum" ? "enum member" : own.kind
          }]);
        });
        return items;
      }
      var inferred = inferVarType(all, head);
      if (
        aliasMatch &&
        decls.typeMembers[lookup] &&
        (!inferred ||
          inferred === head ||
          (!members[inferred] && !decls.typeMembers[inferred]))
      ) {
        inferred = lookup;
      }
      // Known catalog names without a local declaration — `Console.`,
      // `Math.`, `Stack.` — resolve straight to their member list.
      if (!inferred && members[head]) {
        inferred = head;
      }
      if (inferred === "string") {
        addAll(members.string);
      } else if (inferred === "object") {
        objectLiteralKeys(all, head).forEach(function (key) {
          addAll([{ text: key, type: "property", detail: "key" }]);
        });
        addAll(members["*"]);
        return items;
      } else if (inferred === "Array") {
        addAll(members.List);
        addAll(members["*"]);
        return items;
      } else if (inferred === "number") {
        addAll(members.Math);
        addAll(members["*"]);
        return items;
      } else if (inferred && members[inferred]) {
        addAll(members[inferred]);
      } else if (inferred && decls.typeMembers[inferred]) {
        decls.typeMembers[inferred].members.forEach(function (memberName) {
          addAll([{
            text: memberName,
            type: "property",
            detail: decls.typeMembers[inferred].kind
          }]);
        });
      }
    } else if (
      decls.typeMembers[lookup] &&
      decls.typeMembers[lookup].kind === "namespace"
    ) {
      // `A.B.` — walk dotted namespace keys collected by collectDeclarations.
      var nsKey = lookup;
      for (var ci = 1; ci < chain.length; ci += 1) {
        var nextKey = nsKey + "." + chain[ci];
        if (
          !decls.typeMembers[nextKey] ||
          decls.typeMembers[nextKey].kind !== "namespace"
        ) {
          break;
        }
        nsKey = nextKey;
      }
      if (nsKey !== lookup) {
        decls.typeMembers[nsKey].members.forEach(function (memberName) {
          addAll([{
            text: memberName,
            type: "property",
            detail: "namespace"
          }]);
        });
        return items;
      }
    }

    addAll(members[head]);
    addAll(members["*"]);
    return items;
  }

  function isCatalogKeyword(name) {
    var keywords = catalog().keywords || [];
    for (var i = 0; i < keywords.length; i += 1) {
      if (keywords[i].text === name) {
        return true;
      }
    }
    return false;
  }

  function collectDeclarations(content) {
    var variables = [];
    var types = [];
    var typeMembers = {};
    var typeAliases = {};
    var functionReturns = {};
    var seenVar = {};
    var seenType = {};
    if (!content) {
      return {
        variables: variables,
        types: types,
        typeMembers: typeMembers,
        typeAliases: typeAliases,
        functionReturns: functionReturns
      };
    }
    content = content
      .replace(/\/\*[\s\S]*?\*\//g, " ")
      .replace(/\/\/[^\n]*/g, " ");

    function addVar(name, detail, kind) {
      if (!name || seenVar[name] || isCatalogKeyword(name)) {
        return;
      }
      seenVar[name] = true;
      variables.push({ text: name, type: kind || "variable", detail: detail });
    }

    function addType(name, kind) {
      if (!name || seenType[name] || isCatalogKeyword(name)) {
        return;
      }
      seenType[name] = true;
      types.push({ text: name, type: kind || "type", detail: kind || "type" });
    }

    var match;
    var typeRe = /\b(type|class|interface|enum|namespace)\s+([A-Za-z_][A-Za-z0-9_]*)/g;
    while ((match = typeRe.exec(content)) !== null) {
      addType(match[2], match[1]);
    }

    var aliasRe = /\btype\s+([A-Za-z_]\w*)\s*=\s*([^;\n]+)/g;
    while ((match = aliasRe.exec(content)) !== null) {
      typeAliases[match[1]] = match[2].trim();
    }

    var fnRe = /\bfunction(?:\s*<[^<>]*>)?\s+([A-Za-z_][A-Za-z0-9_]*)/g;
    while ((match = fnRe.exec(content)) !== null) {
      addVar(match[1], "function", "method");
    }

    var typedFnRe =
      /(?:^|\n)\s*(?:export\s+)?(?:(async)\s+)?([A-Za-z_][A-Za-z0-9_<>,|.\[\]\s?]*?)\s+function\s+([A-Za-z_][A-Za-z0-9_]*)\s*\(/g;
    while ((match = typedFnRe.exec(content)) !== null) {
      var returnType = match[2] && match[2].trim() !== "async"
        ? normalizeTypeName(match[2])
        : null;
      functionReturns[match[3]] = {
        type: returnType,
        isAsync: Boolean(match[1]) || String(match[2] || "").trim() === "async"
      };
    }

    var colonVarRe = /\b(?:let|const|var)\s+([A-Za-z_][A-Za-z0-9_]*)\s*:/g;
    while ((match = colonVarRe.exec(content)) !== null) {
      addVar(match[1], "variable", "variable");
    }

    var plainVarRe = /\b(?:let|const|var)\s+([A-Za-z_][A-Za-z0-9_]*)\s*=/g;
    while ((match = plainVarRe.exec(content)) !== null) {
      addVar(match[1], "variable", "variable");
    }

    // Plain dotted imports register the last path segment; `as alias`
    // registers the alias instead; namespace wildcards (`util.Ns.*`) bind
    // no single name, so they add nothing.
    var importLineRe =
      /^\s*import\s+([A-Za-z_][A-Za-z0-9_.]*)(\.\*)?\s*(?:as\s+([A-Za-z_][A-Za-z0-9_]*))?\s*;?\s*$/gm;
    while ((match = importLineRe.exec(content)) !== null) {
      if (match[3]) {
        addVar(match[3], "import", "namespace");
      } else if (!match[2]) {
        var parts = match[1].split(".");
        addVar(parts[parts.length - 1], "import", "namespace");
      }
    }

    // Enum values and class/interface members back the completions shown
    // after `Name.` for user-declared types.
    var enumRe = /\benum\s+([A-Za-z_][A-Za-z0-9_]*)\s*\{([^}]*)\}/g;
    while ((match = enumRe.exec(content)) !== null) {
      var enumMembers = [];
      match[2].split(/[,;\n]/).forEach(function (piece) {
        var valueMatch = /^\s*([A-Za-z_][A-Za-z0-9_]*)\s*(?:=|$)/.exec(piece);
        if (valueMatch) {
          enumMembers.push(valueMatch[1]);
        }
      });
      typeMembers[match[1]] = { kind: "enum", members: enumMembers };
    }

    var classRe =
      /\b(?:class|interface)\s+([A-Za-z_][A-Za-z0-9_]*)[^{]*\{([^}]*)\}/g;
    while ((match = classRe.exec(content)) !== null) {
      if (typeMembers[match[1]]) {
        continue;
      }
      var classMembers = [];
      var memberTypes = {};
      match[2].split(/[,;\n]/).forEach(function (piece) {
        var text = piece
          .replace(
            /\b(?:public|private|protected|static|virtual|override|final)\b/g,
            " "
          )
          .trim();
        if (!text) {
          return;
        }
        var methodMatch = /^(?:.*\s)?([A-Za-z_][A-Za-z0-9_]*)\s*\(.*\)\s*\{?$/.exec(
          text
        );
        if (methodMatch) {
          classMembers.push(methodMatch[1]);
          return;
        }
        var fieldText = text.replace(/=.*$/, "").trim();
        var fieldMatch = /^(.*?)\s+([A-Za-z_][A-Za-z0-9_]*)$/.exec(fieldText);
        if (fieldMatch) {
          classMembers.push(fieldMatch[2]);
          memberTypes[fieldMatch[2]] = fieldMatch[1].trim();
        }
      });
      typeMembers[match[1]] = {
        kind: match[0].indexOf("interface") === 0 ||
          /\binterface\b/.test(match[0]) ? "interface" : "class",
        members: classMembers,
        memberTypes: memberTypes
      };
    }

    // Namespace bodies back `Ns.` (and `A.B.` via dotted typeMembers keys).
    // Line-based with brace depth so nested braces (class bodies, object
    // literals) do not leak members into the enclosing namespace.
    function classifyNsDecl(text) {
      var m;
      text = text
        .replace(/^export\s+/, "")
        .replace(
          /^(?:public|private|protected|static|virtual|final|abstract)\s+/g,
          ""
        );
      if ((m = /^(enum|interface|class|namespace)\s+([A-Za-z_]\w*)/.exec(text))) {
        return { name: m[2], kind: m[1] };
      }
      if ((m = /^type\s+([A-Za-z_]\w*)\s*=/.exec(text))) {
        return { name: m[1], kind: "type" };
      }
      if ((m = /^(?:[A-Za-z_]\w*(?:\[\])?\??\s+)?function\s+([A-Za-z_]\w*)/.exec(text))) {
        return { name: m[1], kind: "method" };
      }
      if ((m = /^(?:integer|int|float|string|boolean|any|void)\s+([A-Za-z_]\w*)\s*\(/.exec(text))) {
        return { name: m[1], kind: "method" };
      }
      if ((m = /^(?:let|const|var)\s+([A-Za-z_]\w*)/.exec(text))) {
        return { name: m[1], kind: "variable" };
      }
      return null;
    }

    var nsDepth = 0;
    var nsStack = [];

    function registerNamespace(closed) {
      typeMembers[closed.name] = { kind: "namespace", members: closed.members };
      if (nsStack.length) {
        var parent = nsStack[nsStack.length - 1];
        if (parent.members.indexOf(closed.name) === -1) {
          parent.members.push(closed.name);
        }
        typeMembers[parent.name + "." + closed.name] = {
          kind: "namespace",
          members: closed.members
        };
      }
    }

    content.split("\n").forEach(function (line) {
      var text = line.trim();
      var opens = (text.match(/\{/g) || []).length;
      var closes = (text.match(/\}/g) || []).length;

      if (nsStack.length && nsDepth === nsStack[nsStack.length - 1].bodyDepth) {
        var inner = classifyNsDecl(text);
        if (inner && nsStack[nsStack.length - 1].members.indexOf(inner.name) === -1) {
          nsStack[nsStack.length - 1].members.push(inner.name);
        }
      }

      var nsMatch = /^(?:export\s+)?namespace\s+([A-Za-z_]\w*)\s*\{/.exec(text);
      if (nsMatch) {
        nsStack.push({ name: nsMatch[1], bodyDepth: nsDepth + 1, members: [] });
      }

      nsDepth += opens - closes;
      while (nsStack.length && nsDepth < nsStack[nsStack.length - 1].bodyDepth) {
        registerNamespace(nsStack.pop());
      }
    });
    while (nsStack.length) {
      registerNamespace(nsStack.pop());
    }

    return {
      variables: variables,
      types: types,
      typeMembers: typeMembers,
      typeAliases: typeAliases,
      functionReturns: functionReturns
    };
  }

  function dedupeItems(items) {
    var seen = {};
    var unique = [];
    items.forEach(function (item) {
      var name = item.displayText || item.text;
      if (seen[name]) {
        return;
      }
      seen[name] = true;
      unique.push(item);
    });
    return unique;
  }

  function prioritizeItems(items, group) {
    return (items || []).map(function (item, index) {
      var copy = {};
      Object.keys(item).forEach(function (key) {
        copy[key] = item[key];
      });
      copy.sortText = String(group) + String(1000 + index).slice(1);
      return copy;
    });
  }

  function kindForType(type) {
    switch (type) {
      case "keyword": return monaco.languages.CompletionItemKind.Keyword;
      case "type": return monaco.languages.CompletionItemKind.TypeParameter;
      case "builtin":
      case "method": return monaco.languages.CompletionItemKind.Function;
      case "class": return monaco.languages.CompletionItemKind.Class;
      case "property": return monaco.languages.CompletionItemKind.Property;
      case "namespace": return monaco.languages.CompletionItemKind.Module;
      case "snippet": return monaco.languages.CompletionItemKind.Snippet;
      case "parameter": return monaco.languages.CompletionItemKind.Variable;
      default: return monaco.languages.CompletionItemKind.Value;
    }
  }

  function autoImportEdit(model, path) {
    if (!model || !path) {
      return null;
    }
    var escaped = path.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    var imported = new RegExp(
      "^\\s*import\\s+" + escaped + "\\s*(?:as\\s+[A-Za-z_][A-Za-z0-9_]*)?\\s*;?\\s*$",
      "m"
    ).test(model.getValue());
    if (imported) {
      return null;
    }
    return {
      range: new monaco.Range(1, 1, 1, 1),
      text: "import " + path + "\n"
    };
  }

  function toCompletion(item, range, model) {
    var result = {
      label: item.displayText || item.text,
      kind: kindForType(item.type),
      insertText: item.snippet || item.text,
      range: range
    };
    if (item.importPath) {
      var importEdit = autoImportEdit(model, item.importPath);
      if (importEdit) {
        result.additionalTextEdits = [importEdit];
      }
    }
    if (item.detail) {
      result.detail = item.detail;
      result.documentation = { value: item.detail };
    }
    if (item.sortText) {
      result.sortText = item.sortText;
    }
    if (item.snippet) {
      result.insertTextRules = monaco.languages.CompletionItemInsertTextRule.InsertAsSnippet;
    }
    return result;
  }

  function buildCompletions(model, position) {
    var word = model.getWordUntilPosition(position);
    var range = new monaco.Range(
      position.lineNumber, word.startColumn,
      position.lineNumber, word.endColumn
    );
    var linePrefix = model.getValueInRange({
      startLineNumber: position.lineNumber,
      startColumn: 1,
      endLineNumber: position.lineNumber,
      endColumn: position.column
    });
    var content = model.getValue();
    var chain = dottedChain(linePrefix);
    var list;

    // `import util.` / `import util.Ns.` — path-aware suggestions from the
    // other open playground files (Ctrl+Space also works after bare `import `).
    var importPath = /\bimport\s+([A-Za-z0-9_.]*)$/.exec(linePrefix);
    if (importPath) {
      return importCompletions(importPath[1], model).map(function (item) {
        return toCompletion(item, range, model);
      });
    }

    var destructured = destructuringCompletions(
      linePrefix, model.getLineContent(position.lineNumber), content
    );
    if (destructured) {
      return destructured.map(function (item) { return toCompletion(item, range, model); });
    }

    if (chain.length || /\.\s*[A-Za-z0-9_]*$/.test(linePrefix)) {
      list = memberItemsFor(chain, content);
      if (/\.$/.test(linePrefix.replace(/\s+$/, ""))) {
        range = new monaco.Range(
          position.lineNumber, position.column,
          position.lineNumber, position.column
        );
      }
    } else {
      var wordPrefix = word.word || "";
      // All open files: a type/import declared in another tab belongs in
      // this file's suggestions too.
      var projectDecls = collectDeclarations(allProjectContent());
      var cursorIndex = model.getOffsetAt(position);
      var before = content.slice(0, cursorIndex);
      var objectCtx = objectLiteralContext(before, projectDecls);
      var typeContext = inTypePosition(linePrefix) ||
        inInterfaceTypePosition(linePrefix, before);
      if (objectCtx && objectCtx.kind === "key") {
        var keyItems = (objectCtx.shape.members || []).filter(function (name) {
          return !objectCtx.used[name];
        }).map(function (name) {
          return { text: name, type: "property", detail: "field" };
        });
        list = prefixFilter(keyItems, wordPrefix);
      } else if (objectCtx && objectCtx.kind === "value") {
        var enumItems = enumValueItems(objectCtx.fieldType, projectDecls);
        if (enumItems) {
          list = prefixFilter(enumItems, wordPrefix);
        } else {
          typeContext = true;
        }
      }
      if (!list) {
        if (typeContext) {
          // User-declared interfaces/enums come before the static catalog so
          // Ctrl+Space in an empty type slot surfaces `Gender` immediately.
          var typePool = prioritizeItems(projectDecls.types || [], 0)
            .concat(prioritizeItems(catalog().types || [], 1))
            .concat(prioritizeItems(catalog().keywords || [], 2));
          var rest = prioritizeItems(prefixFilter(
            (catalog().builtins || [])
              .concat(catalog().classes || [])
              .concat(catalog().snippets || [])
              .concat(projectDecls.variables),
            wordPrefix
          ), 3);
          list = prefixFilter(dedupeItems(typePool), wordPrefix).concat(rest);
        } else {
          var pool = []
            .concat(catalog().types || [])
            .concat(catalog().keywords || [])
            .concat(catalog().builtins || [])
            .concat(catalog().classes || [])
            .concat(catalog().snippets || [])
            .concat(projectDecls.types)
            .concat(projectDecls.variables);
          list = prefixFilter(dedupeItems(pool), wordPrefix);
          if (
            wordPrefix.length >= 2 &&
            "import".indexOf(wordPrefix.toLowerCase()) === 0
          ) {
            list.forEach(function (item) {
              if (item.text === "import") {
                item.sortText = "0import";
              }
            });
          }
        }
      }
    }

    return list.map(function (item) { return toCompletion(item, range, model); });
  }

  /* ---------- Monaco language + editor ---------- */

  function maskComments(content) {
    return content
      .replace(/\/\*[\s\S]*?\*\//g, function (match) {
        return match.replace(/[^\n]/g, " ");
      })
      .replace(/\/\/[^\n]*/g, function (match) {
        return new Array(match.length + 1).join(" ");
      });
  }

  function collectDefinitionIndex(content) {
    var index = Object.create(null);
    if (!content) {
      return index;
    }
    var text = maskComments(content);
    function add(name, offset) {
      if (name && index[name] === undefined) {
        index[name] = offset;
      }
    }
    var match;
    var typeRe = /\b(function|class|interface|enum|type|namespace)\s+([A-Za-z_][A-Za-z0-9_]*)/g;
    while ((match = typeRe.exec(text)) !== null) {
      add(match[2], match.index + match[0].lastIndexOf(match[2]));
    }
    var varRe = /\b(let|const|var)\s+([^=;\n]+)/g;
    while ((match = varRe.exec(text)) !== null) {
      var lhs = match[2].trim();
      if (!lhs || lhs.charAt(0) === "{" || lhs.charAt(0) === "[") {
        continue;
      }
      var name = null;
      if (lhs.indexOf(":") >= 0) {
        var colonName = /^\s*([A-Za-z_][A-Za-z0-9_]*)/.exec(lhs);
        name = colonName ? colonName[1] : null;
      } else {
        var ids = lhs.match(/[A-Za-z_][A-Za-z0-9_]*/g);
        name = ids && ids.length ? ids[ids.length - 1] : null;
      }
      if (name) {
        var lhsStart = match.index + match[0].indexOf(match[2]);
        var local = lhs.indexOf(":") >= 0 ? lhs.indexOf(name) : lhs.lastIndexOf(name);
        add(name, lhsStart + local);
      }
    }
    var fnParamRe = /\bfunction(?:\s*<[^<>]*>)?\s+[A-Za-z_][A-Za-z0-9_]*\s*\(([^)]*)\)/g;
    while ((match = fnParamRe.exec(text)) !== null) {
      var params = match[1].split(",");
      var paramsStart = match.index + match[0].indexOf("(");
      params.forEach(function (part) {
        var paramIds = part.match(/[A-Za-z_][A-Za-z0-9_]*/g);
        if (!paramIds || !paramIds.length) {
          return;
        }
        var paramName = paramIds[paramIds.length - 1];
        add(paramName, paramsStart + match[1].indexOf(part) + part.lastIndexOf(paramName));
      });
    }
    return index;
  }

  function findDefinition(model, position) {
    if (!model) {
      return null;
    }
    var word = model.getWordAtPosition(position);
    if (!word) {
      return null;
    }
    var name = word.word;
    function locationFor(source, offset) {
      var pos = source.getPositionAt(offset);
      return {
        uri: source.uri || source.getUri(),
        range: new monaco.Range(
          pos.lineNumber,
          pos.column,
          pos.lineNumber,
          pos.column + name.length
        )
      };
    }
    var current = collectDefinitionIndex(model.getValue());
    if (current[name] !== undefined) {
      return locationFor(model, current[name]);
    }
    var files = project.files || [];
    for (var i = 0; i < files.length; i += 1) {
      var other = models[files[i].name] || getModelFor(files[i]);
      if (!other || other === model || other.isDisposed()) {
        continue;
      }
      var otherIndex = collectDefinitionIndex(other.getValue());
      if (otherIndex[name] !== undefined) {
        return locationFor(other, otherIndex[name]);
      }
    }
    return null;
  }

  function revealDefinitionAt(position) {
    if (!editor || !position) {
      return false;
    }
    var definition = findDefinition(editor.getModel(), position);
    if (!definition) {
      return false;
    }
    editor.setPosition({
      lineNumber: definition.range.startLineNumber,
      column: definition.range.startColumn
    });
    editor.revealPositionInCenterIfOutsideViewport(editor.getPosition());
    editor.focus();
    return true;
  }

  function registerXLanguage() {
    if (monaco.languages.getLanguages().some(function (l) { return l.id === "x"; })) {
      return;
    }

    monaco.languages.register({
      id: "x",
      extensions: [".x"],
      aliases: ["X", "x"]
    });

    monaco.languages.setLanguageConfiguration("x", {
      comments: { lineComment: "//", blockComment: ["/*", "*/"] },
      brackets: [["{", "}"], ["[", "]"], ["(", ")"]],
      autoClosingPairs: [
        { open: "{", close: "}" },
        { open: "[", close: "]" },
        { open: "(", close: ")" },
        { open: "'", close: "'", notIn: ["string", "comment"] },
        { open: "\"", close: "\"", notIn: ["string", "comment"] },
        { open: "`", close: "`", notIn: ["string", "comment"] }
      ],
      surroundingPairs: [
        { open: "{", close: "}" },
        { open: "[", close: "]" },
        { open: "(", close: ")" },
        { open: "'", close: "'" },
        { open: "\"", close: "\"" },
        { open: "`", close: "`" }
      ],
      indentationRules: {
        increaseIndentPattern: /\{$/,
        decreaseIndentPattern: /^\s*\}/
      }
    });

    monaco.languages.setMonarchTokensProvider("x", {
      keywords: [
        "abstract", "as", "async", "await", "break", "case", "catch", "class",
        "const", "continue", "default", "do", "else", "enum", "export",
        "extends", "finally", "for", "function", "if", "import", "in",
        "interface", "let", "match", "namespace", "new", "of", "private",
        "protected", "public", "return", "static", "super", "switch", "this",
        "throw", "try", "virtual", "while", "with", "override", "final",
        "implements", "null", "true", "false", "type"
      ],
      typeKeywords: ["integer", "float", "string", "boolean", "var", "any", "void", "int"],
      builtins: ["print", "println", "typeOf", "System"],
      operators: [
        "=", ">", "<", "!", "~", "?", ":",
        "==", "<=", ">=", "!=", "&&", "||", "++", "--",
        "+", "-", "*", "/", "%", "&", "|", "^", ".", "...",
        "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "=>"
      ],
      symbols: /[=><!~?:&|+\-*/^%]+/,
      escapes: /\\(?:[abfnrtv\\"'0]|x[0-9A-Fa-f]{2}|u[0-9A-Fa-f]{4}|U[0-9A-Fa-f]{8})/,
      tokenizer: {
        root: [
          [/\/\/.*$/, "comment"],
          [/\/\*/, { token: "comment", next: "@blockComment" }],
          [/`/, { token: "string.quote", bracket: "@open", next: "@templateString" }],
          [/"/, { token: "string.quote", bracket: "@open", next: "@doubleString" }],
          [/'/, { token: "string.quote", bracket: "@open", next: "@singleString" }],
          [/@[\w.]+/, "annotation"],
          [/\d+\.\d+([eE][-+]?\d+)?/, "number.float"],
          [/0[xX][0-9a-fA-F]+/, "number.hex"],
          [/\d+/, "number"],
          [/[a-zA-Z_]\w*/, {
            cases: {
              "@typeKeywords": "type",
              "@keywords": "keyword",
              "@builtins": "constant",
              "@default": "identifier"
            }
          }],
          [/[{}()[\]]/, "delimiter.bracket"],
          [/@symbols/, { cases: { "@operators": "operator", "@default": "" } }],
          [/[;,.]/, "delimiter"],
          [/[ \t\r\n]+/, "white"]
        ],
        blockComment: [
          [/[^/*]+/, "comment"],
          [/\*\//, { token: "comment", next: "@pop" }],
          [/[/*]/, "comment"]
        ],
        doubleString: [
          [/[^\\"]+/, "string"],
          [/@escapes/, "string.escape"],
          [/\\./, "string.escape.invalid"],
          [/"/, { token: "string.quote", bracket: "@close", next: "@pop" }]
        ],
        singleString: [
          [/[^\\']+/, "string"],
          [/@escapes/, "string.escape"],
          [/\\./, "string.escape.invalid"],
          [/'/, { token: "string.quote", bracket: "@close", next: "@pop" }]
        ],
        templateString: [
          [/[^\\`{]+/, "string"],
          [/\\./, "string.escape"],
          [/\{\{/, "string"],
          [/\{/, { token: "delimiter.bracket", next: "@templateExpr" }],
          [/`/, { token: "string.quote", bracket: "@close", next: "@pop" }]
        ],
        templateExpr: [
          [/\{/, { token: "delimiter.bracket", next: "@templateExpr" }],
          [/\}/, { token: "delimiter.bracket", next: "@pop" }],
          { include: "@root" }
        ]
      }
    });

    monaco.languages.registerCompletionItemProvider("x", {
      // Only "." triggers the suggest widget. Space/":" were removed —
      // they made every keystroke open suggestions and stole the spacebar.
      triggerCharacters: ["."],
      provideCompletionItems: function (model, position) {
        return { suggestions: buildCompletions(model, position) };
      }
    });

    monaco.languages.registerDefinitionProvider("x", {
      provideDefinition: function (model, position) {
        return findDefinition(model, position);
      }
    });
  }

  function initEditor() {
    registerXLanguage();

    var host = $("editor");
    if (host) {
      host.textContent = "";
    }

    var mainFile = activeFile() || project.files[0];
    var initialModel = getModelFor(mainFile);

    editor = monaco.editor.create(host, {
      model: initialModel,
      theme: monacoThemeName(),
      automaticLayout: true,
      fontSize: 14,
      fontFamily: "ui-monospace, SFMono-Regular, Menlo, Consolas, monospace",
      minimap: { enabled: false },
      scrollBeyondLastLine: false,
      lineNumbers: "on",
      renderLineHighlight: "all",
      matchBrackets: "always",
      bracketPairColorization: { enabled: true },
      guides: { bracketPairs: true },
      autoClosingBrackets: "always",
      autoClosingQuotes: "always",
      autoSurround: "languageDefined",
      tabSize: 4,
      insertSpaces: true,
      wordWrap: "off",
      smoothScrolling: true,
      padding: { top: 8, bottom: 8 },
      unicodeHighlight: { ambiguousCharacters: false },
      overviewRulerLanes: 0,
      scrollbar: { verticalScrollbarSize: 10, horizontalScrollbarSize: 10 }
    });

    editor.onDidChangeModelContent(function () {
      if (!suppressChange) {
        syncActiveFromEditor();
        scheduleWatchRun();
      }
    });

    editor.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyCode.Enter, function () {
      run();
    });
    editor.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyCode.KeyS, function () {
      formatActive();
    });
    // Ctrl+Space only — Alt+Space is the window menu on many Linux desktops.
    editor.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyCode.Space, function () {
      editor.trigger("playground", "editor.action.triggerSuggest", {});
    });
    editor.addCommand(monaco.KeyCode.F12, function () {
      revealDefinitionAt(editor.getPosition());
    });

    // The vendored Monaco build does not expose the definition action on
    // every platform, so wire Ctrl/Cmd+click directly to the provider.
    editor.onMouseDown(function (event) {
      var browserEvent = event.event;
      if (!browserEvent || (!browserEvent.ctrlKey && !browserEvent.metaKey)) {
        return;
      }
      var position = event.target && event.target.position;
      if (!position) {
        return;
      }
      var definition = findDefinition(editor.getModel(), position);
      if (!definition) {
        return;
      }
      browserEvent.preventDefault();
      browserEvent.stopPropagation();
      editor.setPosition({
        lineNumber: definition.range.startLineNumber,
        column: definition.range.startColumn
      });
      editor.revealPositionInCenterIfOutsideViewport(editor.getPosition());
      editor.focus();
    });
  }

  function init() {
    els = {
      run: $("run"),
      status: $("run-status"),
      output: $("output"),
      examples: $("examples"),
      reset: $("reset"),
      format: $("format"),
      fileBar: $("file-bar"),
      activeFileName: $("active-file-name"),
      fatal: $("fatal-bar")
    };

    initOutputTerminal();
    initThemeToggle();
    initSplitter();
    initFullscreen();
    initViewportGate();
    initHelpModal();
    initConfigPanel();

    setStatus("Loading editor…", "busy");

    if (typeof require !== "function") {
      setFatal(
        "Could not load the Monaco editor runtime.\n" +
        "Expected playground/monaco/vs/loader.js to be served over HTTP."
      );
      setStatus("Editor failed to load", "error");
      return;
    }

    window.MonacoEnvironment = {
      getWorkerUrl: function () {
        return MONACO_BASE + "/base/worker/workerMain.js";
      }
    };

    require.config({ paths: { vs: MONACO_BASE } });
    require(["vs/editor/editor.main"], function () {
      try {
        initEditor();
        populateExamples();
        loadInitialCode();
        renderFileBar();
        setFullscreenMode(fullscreenMode, false);
      } catch (error) {
        setFatal("Editor failed to start: " + (error && error.message ? error.message : error));
        setStatus("Editor failed to load", "error");
        return;
      }

      els.run.addEventListener("click", run);
      if (els.format) {
        els.format.addEventListener("click", formatActive);
      }
      els.reset.addEventListener("click", function () {
        if (window.X_PLAYGROUND_EXAMPLES && window.X_PLAYGROUND_EXAMPLES[0]) {
          loadExample(window.X_PLAYGROUND_EXAMPLES[0]);
          els.examples.selectedIndex = 0;
        }
      });

      setStatus("Loading WebAssembly runtime…", "busy");
      spawnWorker();
    }, function (err) {
      setFatal(
        "Could not load Monaco from " + MONACO_BASE + ".\n" +
        "Serve the repo over HTTP from the project root:\n" +
        "  python3 -m http.server 8080"
      );
      setStatus("Editor failed to load", "error");
      try {
        console.error(err);
      } catch (ignore) { /* ignore */ }
    });
  }

  document.addEventListener("DOMContentLoaded", init);
})();
