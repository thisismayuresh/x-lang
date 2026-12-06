// X File Vault — a class-based, multi-module example.
//
// Modules:
//   types.x     enums, interfaces, value objects, path/byte/display helpers
//   crypto.x    vault policy over the general System.utils.Crypto primitives
//   storage.x   bounded-memory logical-stream reader/writer (file or folder)
//   folder.x    deterministic recursive folder scan
//   manifest.x  create/validate/canonicalise/store the JSON manifest
//   cli.x       flags, prompts, progress, threaded piece jobs, commands, help
//
// The format uses PBKDF2-HMAC-SHA-256 for the key and AES-256-CTR plus
// HMAC-SHA-256 for authenticated encryption. The password itself is never
// written to the manifest or any piece; only a salt, nonce, and key-check
// tag are stored.
//
// Run:
//   x run examples/file_vault/file_vault.x help
//   x run examples/file_vault/file_vault.x split archive.tar --pieces 8
//   x run examples/file_vault/file_vault.x split archive.tar --pieces 8 --shred
//   x run examples/file_vault/file_vault.x split photos --pieces 12
//   x run examples/file_vault/file_vault.x merge archive.tar.xvault.json
//   x run examples/file_vault/file_vault.x info archive.tar.xvault.json
//
// See examples/file_vault/README.md for the format and security notes.

import cli.VaultCli

integer function main(string[] args) {
    let VaultCli cli = new VaultCli();
    return cli.run(args);
}
