//! End-to-end tests for `examples/file_vault/file_vault.x` and the host
//! primitives it relies on (`FileSystem` byte chunks + `System.utils.Crypto`).

use std::fs;
use std::path::{Path, PathBuf};

use x_lang::api::{self, run_files_limited, run_files_with};

fn vault_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/file_vault")
}

/// Stage every module next to the entry so `types.x`, `crypto.x`, … resolve
/// exactly as they do when the CLI loads the example directory.
fn vault_files() -> Vec<(String, String)> {
    let mut files = Vec::new();
    let mut entries: Vec<_> = fs::read_dir(vault_directory())
        .expect("read examples/file_vault")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "x"))
        .collect();
    entries.sort();
    for path in entries {
        let name = path
            .file_name()
            .expect("module file name")
            .to_string_lossy()
            .into_owned();
        let content = fs::read_to_string(&path).expect("read module");
        files.push((name, content));
    }
    files
}

fn run_vault(args: &[String]) -> api::RunResult {
    run_files_limited(&vault_files(), Some("file_vault.x"), args, false, 16)
}

fn scratch(name: &str) -> PathBuf {
    let directory =
        std::env::temp_dir().join(format!("xrs-file-vault-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).expect("create scratch directory");
    directory
}

fn sample_bytes(length: usize) -> Vec<u8> {
    (0..length)
        .map(|index| {
            // Includes NUL, 0xFF, and invalid UTF-8 on purpose.
            let mixed = index.wrapping_mul(131).wrapping_add(17);
            (mixed % 256) as u8
        })
        .collect()
}

fn split_args(input: &Path, pieces: usize) -> Vec<String> {
    vec![
        "split".to_string(),
        input.to_string_lossy().into_owned(),
        "--pieces".to_string(),
        pieces.to_string(),
        "--chunk".to_string(),
        "32768".to_string(),
        "--iterations".to_string(),
        "2000".to_string(),
        "--password".to_string(),
        "correct horse battery staple".to_string(),
        "--workers".to_string(),
        "2".to_string(),
        "--quiet".to_string(),
    ]
}

fn merge_args(manifest: &Path, output: &Path, password: &str) -> Vec<String> {
    vec![
        "merge".to_string(),
        manifest.to_string_lossy().into_owned(),
        "--password".to_string(),
        password.to_string(),
        "--output".to_string(),
        output.to_string_lossy().into_owned(),
        "--quiet".to_string(),
    ]
}

fn assert_success(result: &api::RunResult, context: &str) {
    assert!(
        result.ok,
        "{context}: errors: {:?}\noutput: {:?}",
        result.errors, result.output
    );
    assert!(
        matches!(result.exit_code, None | Some(0)),
        "{context}: output {:?}",
        result.output
    );
}

fn assert_failure(result: &api::RunResult, needle: &str, context: &str) {
    assert!(
        result.ok,
        "{context}: expected a handled failure, errors: {:?}",
        result.errors
    );
    assert_eq!(
        result.exit_code,
        Some(1),
        "{context}: output {:?}",
        result.output
    );
    let joined = result.output.join("\n");
    assert!(
        joined.contains(needle),
        "{context}: expected {needle:?} in {joined:?}"
    );
}

#[test]
fn file_vault_round_trips_binary_data_in_chunks() {
    let directory = scratch("roundtrip");
    let input = directory.join("payload.bin");
    let original = sample_bytes(400_000);
    fs::write(&input, &original).expect("write fixture");

    let split = run_vault(&split_args(&input, 5));
    assert_success(&split, "split");

    let manifest = directory.join("payload.bin.xvault.json");
    assert!(manifest.is_file(), "manifest missing");
    let manifest_text = fs::read_to_string(&manifest).expect("read manifest");
    assert!(manifest_text.contains("\"format\": \"XVault\""));
    assert!(manifest_text.contains("\"pieceCount\": 5"));

    for index in 0..5 {
        let piece = directory.join(format!("payload.bin.xvault.part{index:03}"));
        assert!(piece.is_file(), "piece {index} missing");
    }

    fs::remove_file(&input).expect("remove original");
    let restored = directory.join("restored.bin");
    let merge = run_vault(&merge_args(
        &manifest,
        &restored,
        "correct horse battery staple",
    ));
    assert_success(&merge, "merge");
    assert_eq!(
        fs::read(&restored).expect("read restored"),
        original,
        "restored bytes differ"
    );

    let info = run_vault(&["info".to_string(), manifest.to_string_lossy().into_owned()]);
    assert_success(&info, "info");
    assert!(info.output.iter().any(|line| line.contains("XVault v2")));

    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn file_vault_round_trips_a_folder_with_worker_pieces() {
    let directory = scratch("folder");
    let input = directory.join("photos");
    fs::create_dir_all(input.join("sub")).expect("create subdirectory");
    fs::create_dir_all(input.join("empty")).expect("create empty directory");
    fs::write(input.join("a.txt"), b"hello").expect("write text fixture");
    let binary = sample_bytes(75_000);
    fs::write(input.join("sub/b.bin"), &binary).expect("write binary fixture");

    let split = run_vault(&split_args(&input, 3));
    assert_success(&split, "folder split");

    let manifest = directory.join("photos.xvault.json");
    let manifest_text = fs::read_to_string(&manifest).expect("read manifest");
    assert!(manifest_text.contains("\"kind\": \"folder\""));

    let info = run_vault(&["info".to_string(), manifest.to_string_lossy().into_owned()]);
    assert_success(&info, "folder info");
    assert!(info.output.iter().any(|line| line.contains("kind:")));

    fs::remove_dir_all(&input).expect("remove original folder");
    let restored = directory.join("restored");
    let merge = run_vault(&merge_args(
        &manifest,
        &restored,
        "correct horse battery staple",
    ));
    assert_success(&merge, "folder merge");

    assert_eq!(
        fs::read(restored.join("a.txt")).expect("read restored text"),
        b"hello"
    );
    assert_eq!(
        fs::read(restored.join("sub/b.bin")).expect("read restored binary"),
        binary
    );
    assert!(restored.join("empty").is_dir(), "empty directory was lost");

    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn file_vault_shreds_the_original_file_after_split() {
    let directory = scratch("shred-file");
    let input = directory.join("gone.bin");
    let original = sample_bytes(150_000);
    fs::write(&input, &original).expect("write fixture");

    let mut args = split_args(&input, 3);
    args.push("--shred".to_string());
    args.push("--shred-passes".to_string());
    args.push("2".to_string());
    let split = run_vault(&args);
    assert_success(&split, "shred split");
    assert!(!input.exists(), "shred did not remove the original file");

    let manifest = directory.join("gone.bin.xvault.json");
    let restored = directory.join("restored.bin");
    let merge = run_vault(&merge_args(
        &manifest,
        &restored,
        "correct horse battery staple",
    ));
    assert_success(&merge, "shred merge");
    assert_eq!(
        fs::read(&restored).expect("read restored"),
        original,
        "vault did not survive shredding"
    );

    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn file_vault_shreds_the_original_folder_after_split() {
    let directory = scratch("shred-folder");
    let input = directory.join("photos");
    fs::create_dir_all(input.join("sub")).expect("create subdirectory");
    fs::create_dir_all(input.join("empty")).expect("create empty directory");
    fs::write(input.join("a.txt"), b"hello").expect("write text fixture");
    let binary = sample_bytes(70_000);
    fs::write(input.join("sub/b.bin"), &binary).expect("write binary fixture");

    let mut args = split_args(&input, 3);
    args.push("--shred".to_string());
    let split = run_vault(&args);
    assert_success(&split, "shred folder split");
    assert!(!input.exists(), "shred did not remove the original folder");

    let manifest = directory.join("photos.xvault.json");
    let restored = directory.join("restored");
    let merge = run_vault(&merge_args(
        &manifest,
        &restored,
        "correct horse battery staple",
    ));
    assert_success(&merge, "shred folder merge");
    assert_eq!(
        fs::read(restored.join("a.txt")).expect("read restored text"),
        b"hello"
    );
    assert_eq!(
        fs::read(restored.join("sub/b.bin")).expect("read restored binary"),
        binary
    );
    assert!(restored.join("empty").is_dir(), "empty directory was lost");

    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn file_system_overwrite_bytes_writes_in_place_without_truncating() {
    let source = r#"
import System.io.FileSystem

function main(string[] args) {
    let string path = args[0];
    FileSystem.writeBytes(path, [9, 8, 7, 6, 5]);
    FileSystem.overwriteBytes(path, 1, [42, 43]);
    print(FileSystem.size(path));
    print(FileSystem.readBytes(path, 0, 5));
    FileSystem.deleteFile(path);
}
"#;

    let directory = scratch("overwrite-bytes");
    let path = directory.join("bytes.bin");
    let result = run_files_with(
        &[("main.x".to_string(), source.to_string())],
        Some("main.x"),
        &[path.to_string_lossy().into_owned()],
        false,
    );
    assert_success(&result, "overwrite bytes");
    assert_eq!(
        result.output,
        vec!["5".to_string(), "[9, 42, 43, 6, 5]".to_string()]
    );

    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn file_vault_rejects_a_wrong_password_without_writing_output() {
    let directory = scratch("wrong-password");
    let input = directory.join("secret.bin");
    fs::write(&input, sample_bytes(90_000)).expect("write fixture");

    let split = run_vault(&split_args(&input, 3));
    assert_success(&split, "split");

    let manifest = directory.join("secret.bin.xvault.json");
    let output = directory.join("should-not-exist.bin");
    let merge = run_vault(&merge_args(&manifest, &output, "not the password"));
    assert_failure(&merge, "Wrong password", "wrong password");
    assert!(!output.exists(), "failed merge left an output file behind");

    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn file_vault_detects_a_tampered_piece_and_cleans_up() {
    let directory = scratch("tamper");
    let input = directory.join("tamper.bin");
    fs::write(&input, sample_bytes(120_000)).expect("write fixture");

    let split = run_vault(&split_args(&input, 4));
    assert_success(&split, "split");

    let manifest = directory.join("tamper.bin.xvault.json");
    let piece = directory.join("tamper.bin.xvault.part002");
    let mut bytes = fs::read(&piece).expect("read piece");
    bytes[7] ^= 0x5a;
    fs::write(&piece, bytes).expect("tamper with piece");

    let output = directory.join("tampered-output.bin");
    let merge = run_vault(&merge_args(
        &manifest,
        &output,
        "correct horse battery staple",
    ));
    assert_failure(&merge, "integrity check", "tampered piece");
    assert!(!output.exists(), "failed merge left an output file behind");

    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn file_system_byte_chunks_and_crypto_exports_work_from_x() {
    let source = r#"
import System.io.FileSystem
import System.utils.Crypto

function main(string[] args) {
    let string path = args[0];
    FileSystem.writeBytes(path, [0, 1, 2, 253, 254, 255]);
    FileSystem.appendBytes(path, "AB");
    print(FileSystem.size(path));
    print(FileSystem.readBytes(path, 1, 3));
    FileSystem.writeBytes(path, [9, 8, 7]);

    let integer[] salt = Crypto.randomBytes(16);
    let integer[] key = Crypto.pbkdf2("password", salt, 2, 32);
    let integer[] nonce = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
    let integer[] plain = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9];
    let integer[] cipher = Crypto.streamXor(plain, key, nonce, 0);
    let integer[] restored = Crypto.streamXor(cipher, key, nonce, 0);
    print(restored);
    print(Crypto.sha256("abc"));
    print(Crypto.hmacSha256("key", "data").length);
    FileSystem.deleteFile(path);
}
"#;

    let directory = scratch("byte-api");
    let path = directory.join("bytes.bin");
    let result = run_files_with(
        &[("main.x".to_string(), source.to_string())],
        Some("main.x"),
        &[path.to_string_lossy().into_owned()],
        false,
    );
    assert_success(&result, "byte api");
    assert_eq!(
        result.output,
        vec![
            "8".to_string(),
            "[1, 2, 253]".to_string(),
            "[0, 1, 2, 3, 4, 5, 6, 7, 8, 9]".to_string(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".to_string(),
            "64".to_string(),
        ]
    );

    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn file_vault_usage_errors_return_exit_two() {
    let result = run_files_limited(&vault_files(), Some("file_vault.x"), &[], false, 16);
    assert!(result.ok, "errors: {:?}", result.errors);
    assert_eq!(result.exit_code, Some(2));
    assert!(result.output.iter().any(|line| line.contains("Usage:")));
}
