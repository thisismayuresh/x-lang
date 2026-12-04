#!/usr/bin/env node
/*
 * Copy the freshly built `xlsp` binary into the extension's `server/`
 * directory so `vsce package` embeds it. Run from the repository root:
 *
 *   cargo build --release --bin xlsp
 *   cd vscode-xlang && npm run bundle-server && npm run compile
 *
 * The packaged .vsix is platform-specific (the binary is native), which
 * is why auto-detection and `xlang.serverPath` still exist.
 */

"use strict";

const fs = require("fs");
const path = require("path");

const extensionRoot = path.resolve(__dirname, "..");
const repoRoot = path.resolve(extensionRoot, "..");
const exe = process.platform === "win32" ? "xlsp.exe" : "xlsp";
const source = path.join(repoRoot, "target", "release", exe);
const destination = path.join(extensionRoot, "server", exe);

if (!fs.existsSync(source)) {
    console.error(
        `[bundle-server] ${source} is missing.\n` +
        "Build it first from the repository root:\n" +
        "  cargo build --release --bin xlsp"
    );
    process.exit(1);
}

fs.mkdirSync(path.dirname(destination), { recursive: true });
fs.copyFileSync(source, destination);
if (process.platform !== "win32") {
    fs.chmodSync(destination, 0o755);
}

console.log(`[bundle-server] copied ${source} -> ${destination}`);
