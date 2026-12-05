# X File Vault

`file_vault.x` is a streaming, password-protected splitter for X. It cuts a
single file **or a whole folder** into N pieces, encrypts every piece, writes
a small authenticated manifest, and can later verify and merge the pieces back
into the original bytes and directory tree.

It is designed for large inputs: split reads bounded chunks per piece and
merge walks the pieces once, so a file of several gigabytes never has to fit
in memory. Pieces are encrypted by `System.concurrent.Thread` workers; the
`--workers` flag bounds how many piece jobs are in flight at once.

The example is deliberately multi-module:

| Module | Responsibility |
| --- | --- |
| `file_vault.x` | Entry point; constructs `VaultCli` and forwards `args`. |
| `cli.x` | Flags, prompts, progress, split/merge/info commands, help. |
| `types.x` | Enums, interfaces, facets, manifest value objects, byte/path/display helpers. |
| `crypto.x` | Names the vault's crypto policy over `System.utils.Crypto`. |
| `storage.x` | Random-access reader (per worker) and sequential stream writer (file or folder). |
| `folder.x` | Deterministic recursive folder scan. |
| `manifest.x` | Manifest creation, validation, canonicalisation, JSON storage. |

```sh
# Split a file into 8 pieces with 4 worker jobs, prompting twice for the password.
x run examples/file_vault/file_vault.x split archive.tar --pieces 8 --workers 4

# Split a folder tree (empty directories are preserved).
x run examples/file_vault/file_vault.x split photos --pieces 12

# Split, then overwrite and unlink the original once the vault is written.
x run examples/file_vault/file_vault.x split archive.tar --pieces 8 --shred

# Inspect the manifest without decrypting anything.
x run examples/file_vault/file_vault.x info archive.tar.xvault.json

# Merge the pieces; the password is prompted for.
x run examples/file_vault/file_vault.x merge archive.tar.xvault.json
```

The pieces are written beside the input by default:

```text
archive.tar.xvault.json
archive.tar.xvault.part000
archive.tar.xvault.part001
...
```

Pass `--out DIR` to write them somewhere else, or `--output PATH` to restore
a file or folder to a specific name.

## Options

```text
split <file|folder>
  -n, --pieces <n>          Number of pieces (default 4, max 100000)
  -p, --password <text>     Password; prompted and confirmed when omitted
      --password-env <name> Read the password from an environment variable
  -o, --out <directory>     Output directory (default: input directory)
  -c, --chunk <bytes>       I/O chunk size, 4096..67108864 (default 524288)
  -i, --iterations <n>      PBKDF2 iterations, 1000..10000000 (default 120000)
  -w, --workers <n>         Concurrent piece workers, 1..64 (default 4)
      --shred               Overwrite and delete the original after the vault is written
      --shred-passes <n>    Random-byte overwrite passes for --shred, 1..7 (default 3)
      --overwrite           Replace existing piece/manifest files
  -q, --quiet               Suppress progress output
  -h, --help                Show help

merge <manifest>
  -p, --password <text>     Password; prompted when omitted
      --password-env <name> Read the password from an environment variable
  -o, --output <path>       Restore here (default: original name beside manifest)
      --overwrite           Replace an existing output file or folder
  -q, --quiet               Suppress progress output
  -h, --help                Show help
```

Every option that takes a value accepts both `--name value` and
`--name=value`. Use `--` to stop option parsing when a filename starts with
`-`. Mistakes, a wrong password, a missing piece, or a modified piece return
a non-zero exit code and print a single `x-vault: …` line.

## On-disk format

The manifest is plain JSON so it can be inspected without the password:

```json
{
  "format": "XVault",
  "version": 2,
  "kind": "file",
  "cipher": "AES-256-CTR+HMAC-SHA-256",
  "kdf": "PBKDF2-HMAC-SHA256",
  "iterations": 120000,
  "salt": "…32 hex digits…",
  "nonce": "…32 hex digits…",
  "pieceCount": 8,
  "pieceSize": 131072,
  "totalSize": 1048576,
  "chunkSize": 524288,
  "originalName": "archive.tar",
  "keyCheck": "…64 hex digits…",
  "entries": [
    {"path": "archive.tar", "size": 1048576}
  ],
  "directories": [],
  "pieces": [
    {
      "index": 0,
      "file": "archive.tar.xvault.part000",
      "length": 131072,
      "tag": "…64 hex digits…"
    }
  ],
  "mac": "…64 hex digits…"
}
```

A folder vault sets `"kind": "folder"` and lists each file under `entries`
with a `/`-separated relative path; `directories` records the (possibly empty)
folders so an empty directory survives the round-trip. Piece files contain raw
ciphertext only. Their names are stored in the manifest, so moving the whole
vault directory together keeps the relative references valid.

## Cryptographic construction

The example uses the host-only `System.utils.Crypto` building blocks:

1. **Key derivation** — a random 16-byte salt and PBKDF2-HMAC-SHA-256
   produce a 32-byte key from the password. The iteration count is stored in
   the manifest and may be raised with `--iterations`.
2. **Encryption** — the key encrypts a stream with AES-256 in counter mode
   (`Crypto.aes256CtrXor`). A random 16-byte nonce is stored in the manifest,
   and each chunk passes its absolute stream offset so the keystream position
   stays aligned across chunks and pieces.
3. **Integrity** — each chunk's ciphertext is hashed with SHA-256, the chunk
   hashes are concatenated, and the piece tag is an HMAC-SHA-256 over that
   string. The whole manifest is authenticated with another HMAC. A modified
   piece or manifest, and a wrong password, are therefore detected before the
   merge succeeds.
4. **Cleanup** — if a merge fails after it has started writing, the partial
   output file or folder is deleted.

## Shredding the original

`split --shred` runs only **after** the manifest and every piece have been
written. For a file it streams random bytes over the whole file in 1 MiB
chunks (`FileSystem.overwriteBytes`), repeats that for `--shred-passes`
passes, then calls `FileSystem.deleteFile` to unlink the directory entry. For
a folder it overwrites each file, deletes the files, removes the directories
from the deepest up, and finally removes the folder itself. The vault is the
authoritative copy from that point on.

This is **best-effort secure deletion**, not a hardware guarantee. A normal
unlink already removes the directory entry (it is not a recycle bin), but the
old blocks can survive on copy-on-write or journaling filesystems, snapshots,
backups, and SSDs with wear-levelling. If the input had multiple hard links,
overwriting the shared inode covers the content, but the other links must be
removed separately. Encrypting the data is the durable protection; shredding
only shortens the window in which plaintext remains on the volume.

The primitives are implemented in [`src/crypto.rs`](../../src/crypto.rs) with
RFC/FIPS test vectors and exposed through [`src/builtins.rs`](../../src/builtins.rs).

### Security notes

- This is a **teaching example**, not an audited backup product. The
  construction is straightforward but has not received a third-party review.
- Passing `--password` on the command line exposes it to process listings and
  shell history. Omit it to be prompted, or use `--password-env` for scripts.
  `Console.input` does not hide typed characters yet, so avoid shoulder-surfing.
- There is no password recovery. Losing the password loses the file.
- The manifest is authenticated but not hidden: filenames, sizes, iteration
  count, salts, and piece tags are visible to anyone holding it.
- The example uses the host filesystem, so it runs from the CLI, not in the
  browser playground (`FileSystem` and `Crypto` are compiled out of
  `xrs.wasm`).

## How split and merge work

Splitting builds one `SplitJob` per piece. Each job owns a `VaultRandomReader`
that maps the piece's absolute byte range onto the input file or folder
entries, so no two jobs share a cursor:

1. A worker reads at most `--chunk` bytes at its piece offset.
2. It encrypts the chunk with the absolute stream offset.
3. It writes the ciphertext to its own piece file and hashes it.
4. After the last chunk it emits the piece tag and returns the manifest entry.

`--workers` starts that many `Thread.start` jobs, joins them in order, then
starts the next batch; the manifest always lists pieces by index. The VM's
current worker model is **eager/serialized** (`Thread.start` runs the function
on the interpreter thread and `join()` returns the stored result), so the
jobs are structurally parallel but do not speed up yet. The job split — one
independent reader and one piece file per worker — is exactly what true
parallel workers need, and no vault code changes when the VM grows them.

Merging walks the pieces once in index order, validates each piece size, hashes
and decrypts each chunk, verifies the piece tag, and appends the plaintext to
the output through `VaultStreamWriter`. Memory use is a small multiple of the
chunk size, independent of total file size. Piece count only controls the cut
points (`ceil(totalSize / pieces)` per piece); it does not affect streaming
cost. A very large piece count creates many small files, and a very small
chunk size makes the per-chunk HMAC calls the bottleneck.
