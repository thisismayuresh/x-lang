// Shared types, constants, and tiny value objects for the X File Vault.
//
// Keeping these here lets the CLI, crypto, manifest, storage, and folder
// modules agree on one vocabulary without importing each other.

import System.io.FileSystem
import System.utils.Math

export enum VaultKind {
    FILE = "file",
    FOLDER = "folder",
}

export enum VaultCommand {
    SPLIT = "split",
    MERGE = "merge",
    INFO = "info",
    HELP = "help",
    VERSION = "version",
}

export enum VaultCipher {
    AES_256_CTR_HMAC_SHA_256 = "AES-256-CTR+HMAC-SHA-256",
}

export interface PasswordProvider {
    string resolve(boolean confirm, boolean quiet);
}

export interface ProgressListener {
    void report(string phase, integer done, integer total);
}

export interface CommandHandler {
    integer run(string[] args);
}

export interface ManifestStore {
    any read(string path);
    void write(string path, any manifest);
}

export interface ChunkReader {
    integer[] read(integer length);
}

export interface ChunkWriter {
    void write(integer[] bytes);
    void finish();
    void cleanup();
}

export class VaultSpec {
    public static string FORMAT_NAME = "XVault";
    public static integer FORMAT_VERSION = 2;
    public static string KDF_NAME = "PBKDF2-HMAC-SHA256";
    public static string KEY_CHECK_LABEL = "x-vault:key-check:v2";
    public static string CIPHER_NAME = "AES-256-CTR+HMAC-SHA-256";
    public static string KIND_FILE = "file";
    public static string KIND_FOLDER = "folder";
    public static string COMMAND_SPLIT = "split";
    public static string COMMAND_MERGE = "merge";
    public static string COMMAND_INFO = "info";
    public static string COMMAND_HELP = "help";
    public static string COMMAND_VERSION = "version";

    public static integer DEFAULT_PIECES = 4;
    public static integer DEFAULT_CHUNK_SIZE = 524288;
    public static integer DEFAULT_ITERATIONS = 120000;
    public static integer MIN_CHUNK_SIZE = 4096;
    public static integer MAX_CHUNK_SIZE = 67108864;
    public static integer MIN_ITERATIONS = 1000;
    public static integer MAX_ITERATIONS = 10000000;
    public static integer MAX_PIECES = 100000;
    public static integer DEFAULT_WORKERS = 4;
    public static integer MAX_WORKERS = 64;
    public static integer DEFAULT_SHRED_PASSES = 3;
    public static integer MAX_SHRED_PASSES = 7;
    public static integer SHRED_CHUNK_SIZE = 1048576;
}

export class SplitOptions {
    public any password = null;
    public any passwordEnv = null;
    public integer pieces = VaultSpec.DEFAULT_PIECES;
    public any out = null;
    public integer chunk = VaultSpec.DEFAULT_CHUNK_SIZE;
    public integer iterations = VaultSpec.DEFAULT_ITERATIONS;
    public integer workers = VaultSpec.DEFAULT_WORKERS;
    public boolean shred = false;
    public integer shredPasses = VaultSpec.DEFAULT_SHRED_PASSES;
    public boolean overwrite = false;
    public boolean quiet = false;
    public boolean help = false;
    public string[] positionals = [];
}

export class MergeOptions {
    public any password = null;
    public any passwordEnv = null;
    public any output = null;
    public boolean overwrite = false;
    public boolean quiet = false;
    public boolean help = false;
    public string[] positionals = [];
}

export class VaultEntry {
    public string path;
    public integer size;

    public VaultEntry(string path, integer size) {
        this.path = path;
        this.size = size;
    }

    public any toJson() {
        return {"path": this.path, "size": this.size};
    }

    public static VaultEntry fromJson(any value, string label) {
        if (typeOf(value) !== "object") {
            throw new IllegalArgumentException(label + " is not an object");
        }
        if (typeOf(value.path) !== "string" || typeOf(value.size) !== "number") {
            throw new IllegalArgumentException(label + " needs string path and numeric size");
        }
        let integer size = value.size;
        if (size < 0) {
            throw new IllegalArgumentException(label + " has a negative size");
        }
        return new VaultEntry(value.path, size);
    }
}

export class VaultPiece {
    public integer index;
    public string file;
    public integer length;
    public string tag;

    public VaultPiece(integer index, string file, integer length, string tag) {
        this.index = index;
        this.file = file;
        this.length = length;
        this.tag = tag;
    }

    public any toJson() {
        return {
            "index": this.index,
            "file": this.file,
            "length": this.length,
            "tag": this.tag,
        };
    }

    public static VaultPiece fromJson(any value, integer expectedIndex) {
        if (typeOf(value) !== "object") {
            throw new IllegalArgumentException(
                "Manifest piece " + expectedIndex.toString() + " is not an object"
            );
        }
        if (typeOf(value.index) !== "number" || value.index !== expectedIndex) {
            throw new IllegalArgumentException(
                "Manifest piece " + expectedIndex.toString() + " has the wrong index"
            );
        }
        if (typeOf(value.file) !== "string" || typeOf(value.tag) !== "string") {
            throw new IllegalArgumentException(
                "Manifest piece " + expectedIndex.toString() + " is malformed"
            );
        }
        if (typeOf(value.length) !== "number" || value.length < 0) {
            throw new IllegalArgumentException(
                "Manifest piece " + expectedIndex.toString() + " has no valid length"
            );
        }
        let string file = value.file;
        if (file.length === 0 || file.contains("/") || file.contains("\\")) {
            throw new IllegalArgumentException(
                "Manifest piece " + expectedIndex.toString() + " has an unsafe file name"
            );
        }
        return new VaultPiece(expectedIndex, file, value.length, value.tag);
    }
}

export class VaultScan {
    public VaultEntry[] files;
    public string[] directories;

    public VaultScan(VaultEntry[] files, string[] directories) {
        this.files = files;
        this.directories = directories;
    }
}

export class VaultBytes {
    public static integer[] ofString(string text) {
        let integer[] bytes = [];
        for (let string character of text) {
            bytes.push(character.codePointAt(0));
        }
        return bytes;
    }

    public static string toHex(integer[] bytes) {
        let string digits = "0123456789abcdef";
        let string text = "";

        for (let integer byte of bytes) {
            if (byte < 0 || byte > 255) {
                throw new IllegalArgumentException(
                    "Byte value out of range: " + byte.toString()
                );
            }
            let integer high = Math.floor(byte / 16);
            let integer low = byte % 16;
            text = text + digits.charAt(high) + digits.charAt(low);
        }
        return text;
    }

    public static integer[] fromHex(string text, string label) {
        if (text.length % 2 !== 0) {
            throw new IllegalArgumentException(label + " has an odd number of hex digits");
        }

        let integer[] bytes = [];
        let integer index = 0;
        while (index < text.length) {
            let integer high = VaultBytes.hexNibble(text.charAt(index), label);
            let integer low = VaultBytes.hexNibble(text.charAt(index + 1), label);
            bytes.push(high * 16 + low);
            index = index + 2;
        }
        return bytes;
    }

    private static integer hexNibble(string character, string label) {
        if (character >= "0" && character <= "9") {
            return character.codePointAt(0) - "0".codePointAt(0);
        }
        if (character >= "a" && character <= "f") {
            return character.codePointAt(0) - "a".codePointAt(0) + 10;
        }
        if (character >= "A" && character <= "F") {
            return character.codePointAt(0) - "A".codePointAt(0) + 10;
        }
        throw new IllegalArgumentException(
            label + " contains a non-hex character: " + character
        );
    }
}

export class VaultDisplay {
    public static string VERSION = "x-vault 2.0";

    public static string humanBytes(integer bytes) {
        if (bytes >= 1099511627776) {
            return VaultDisplay.roundOne(bytes / 1099511627776) + " TiB";
        }
        if (bytes >= 1073741824) {
            return VaultDisplay.roundOne(bytes / 1073741824) + " GiB";
        }
        if (bytes >= 1048576) {
            return VaultDisplay.roundOne(bytes / 1048576) + " MiB";
        }
        if (bytes >= 1024) {
            return VaultDisplay.roundOne(bytes / 1024) + " KiB";
        }
        return bytes.toString() + " bytes";
    }

    public static string roundOne(number value) {
        return (Math.round(value * 10) / 10).toString();
    }
}

export class VaultPaths {
    public static string directoryOf(string path) {
        let integer slash = path.lastIndexOf("/");
        let integer backslash = path.lastIndexOf("\\");
        let integer cut = slash > backslash ? slash : backslash;

        if (cut < 0) {
            return ".";
        }
        if (cut === 0) {
            return "/";
        }
        return path.substring(0, cut);
    }

    public static string baseNameOf(string path) {
        let integer slash = path.lastIndexOf("/");
        let integer backslash = path.lastIndexOf("\\");
        let integer cut = slash > backslash ? slash : backslash;

        if (cut < 0) {
            return path;
        }
        return path.substring(cut + 1);
    }

    public static string join(string directory, string name) {
        if (directory.length === 0 || directory === ".") {
            return name;
        }
        if (directory.endsWith("/")) {
            return directory + name;
        }
        return directory + "/" + name;
    }

    public static string pieceFilePath(string vaultBase, integer index, integer pieceCount) {
        let integer width = pieceCount.toString().length;
        if (width < 3) {
            width = 3;
        }
        return vaultBase + ".part" + index.toString().padStart(width, "0");
    }

    public static void validateRelative(string path, string label) {
        if (path.length === 0) {
            throw new IllegalArgumentException(label + " is empty");
        }
        if (path.startsWith("/") || path.startsWith("\\") || path.contains(":")) {
            throw new IllegalArgumentException(label + " must be relative: " + path);
        }
        if (path.contains("\\")) {
            throw new IllegalArgumentException(label + " must use '/' separators: " + path);
        }
        let string[] parts = path.split("/");
        for (let string part of parts) {
            if (part.length === 0 || part === "." || part === "..") {
                throw new IllegalArgumentException(label + " has an unsafe segment: " + path);
            }
        }
    }

    public static void removeTree(string path) {
        if (FileSystem.exists(path)) {
            if (FileSystem.isDirectory(path)) {
                for (let string name of FileSystem.listDirectory(path)) {
                    VaultPaths.removeTree(VaultPaths.join(path, name));
                }
                FileSystem.deleteDirectory(path);
            } else {
                FileSystem.deleteFile(path);
            }
        }
    }
}
