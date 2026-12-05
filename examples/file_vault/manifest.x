// JSON manifest creation, validation, canonicalisation, and storage.

import System.io.FileSystem
import System.utils.JSON
import System.utils.Math
import types.{
    ManifestStore,
    VaultBytes,
    VaultCipher,
    VaultEntry,
    VaultPaths,
    VaultPiece,
    VaultSpec
}

export class JsonManifestCodec implements ManifestStore {
    public any read(string path) {
        if (!FileSystem.exists(path)) {
            throw new FileSystemException("Manifest does not exist: " + path);
        }
        if (!FileSystem.isFile(path)) {
            throw new FileSystemException("Manifest path is not a file: " + path);
        }
        let any manifest = JSON.parse(FileSystem.readText(path));
        JsonManifestCodec.validate(manifest);
        return manifest;
    }

    public void write(string path, any manifest) {
        FileSystem.writeText(path, JSON.toJSON(manifest, 2));
    }

    public any create(
        string kind,
        integer iterations,
        string salt,
        string nonce,
        integer pieceCount,
        integer pieceSize,
        integer totalSize,
        integer chunkSize,
        string originalName,
        string keyCheck,
        VaultEntry[] entries,
        string[] directories,
        VaultPiece[] pieces
    ) {
        let any[] entryJson = [];
        for (let VaultEntry entry of entries) {
            entryJson.push(entry.toJson());
        }
        let any[] pieceJson = [];
        for (let VaultPiece piece of pieces) {
            pieceJson.push(piece.toJson());
        }

        return {
            "format": VaultSpec.FORMAT_NAME,
            "version": VaultSpec.FORMAT_VERSION,
            "kind": kind,
            "cipher": VaultSpec.CIPHER_NAME,
            "kdf": VaultSpec.KDF_NAME,
            "iterations": iterations,
            "salt": salt,
            "nonce": nonce,
            "pieceCount": pieceCount,
            "pieceSize": pieceSize,
            "totalSize": totalSize,
            "chunkSize": chunkSize,
            "originalName": originalName,
            "keyCheck": keyCheck,
            "entries": entryJson,
            "directories": directories,
            "pieces": pieceJson,
        };
    }

    public string canonical(any manifest) {
        let any[] entries = [];
        for (let any entry of manifest.entries) {
            entries.push([entry.path, entry.size]);
        }
        let any[] pieces = [];
        for (let any piece of manifest.pieces) {
            pieces.push([piece.index, piece.file, piece.length, piece.tag]);
        }

        let any[] data = [
            manifest.format,
            manifest.version,
            manifest.kind,
            manifest.cipher,
            manifest.kdf,
            manifest.iterations,
            manifest.salt,
            manifest.nonce,
            manifest.pieceCount,
            manifest.pieceSize,
            manifest.totalSize,
            manifest.chunkSize,
            manifest.originalName,
            manifest.keyCheck,
            entries,
            manifest.directories,
            pieces,
        ];
        return JSON.toJSON(data);
    }

    public VaultEntry[] entries(any manifest) {
        let VaultEntry[] entries = [];
        for (let any item of manifest.entries) {
            entries.push(VaultEntry.fromJson(item, "Manifest entry"));
        }
        return entries;
    }

    public VaultPiece[] pieces(any manifest) {
        let any[] slots = [];
        for (let integer index = 0; index < manifest.pieceCount; index = index + 1) {
            slots.push(null);
        }
        for (let any item of manifest.pieces) {
            let integer index = item.index;
            slots[index] = VaultPiece.fromJson(item, index);
        }
        let VaultPiece[] pieces = [];
        for (let any slot of slots) {
            if (slot === null) {
                throw new IllegalArgumentException("Manifest is missing a piece");
            }
            pieces.push(slot);
        }
        return pieces;
    }

    public static void validate(any manifest) {
        if (typeOf(manifest) !== "object") {
            throw new IllegalArgumentException("Manifest is not a JSON object");
        }
        if (manifest.format !== VaultSpec.FORMAT_NAME) {
            throw new IllegalArgumentException(
                "Not an X File Vault manifest (format: " + manifest.format + ")"
            );
        }
        if (manifest.version !== VaultSpec.FORMAT_VERSION) {
            throw new IllegalArgumentException(
                "Unsupported vault version: " + manifest.version.toString()
            );
        }
        if (manifest.kind !== VaultSpec.KIND_FILE
            && manifest.kind !== VaultSpec.KIND_FOLDER) {
            throw new IllegalArgumentException("Unsupported vault kind: " + manifest.kind);
        }
        if (manifest.cipher !== VaultSpec.CIPHER_NAME) {
            throw new IllegalArgumentException("Unsupported cipher: " + manifest.cipher);
        }
        if (manifest.kdf !== VaultSpec.KDF_NAME) {
            throw new IllegalArgumentException("Unsupported KDF: " + manifest.kdf);
        }
        if (typeOf(manifest.entries) !== "Array") {
            throw new IllegalArgumentException("Manifest entries field is not an array");
        }
        if (typeOf(manifest.directories) !== "Array") {
            throw new IllegalArgumentException("Manifest directories field is not an array");
        }
        if (typeOf(manifest.pieces) !== "Array") {
            throw new IllegalArgumentException("Manifest pieces field is not an array");
        }
        if (typeOf(manifest.originalName) !== "string" || manifest.originalName.length === 0) {
            throw new IllegalArgumentException("Manifest originalName is missing");
        }
        if (VaultPaths.baseNameOf(manifest.originalName) !== manifest.originalName) {
            throw new IllegalArgumentException("Manifest originalName is not a plain name");
        }
        if (typeOf(manifest.iterations) !== "number"
            || typeOf(manifest.pieceCount) !== "number"
            || typeOf(manifest.pieceSize) !== "number"
            || typeOf(manifest.totalSize) !== "number"
            || typeOf(manifest.chunkSize) !== "number") {
            throw new IllegalArgumentException("Manifest has non-numeric numeric fields");
        }
        if (manifest.pieces.length !== manifest.pieceCount) {
            throw new IllegalArgumentException(
                "Manifest lists " + manifest.pieces.length.toString()
                + " pieces but declares " + manifest.pieceCount.toString()
            );
        }

        let integer entriesTotal = 0;
        for (let any entry of manifest.entries) {
            let VaultEntry parsed = VaultEntry.fromJson(entry, "Manifest entry");
            VaultPaths.validateRelative(parsed.path, "Manifest entry");
            entriesTotal = entriesTotal + parsed.size;
        }
        if (entriesTotal !== manifest.totalSize) {
            throw new IllegalArgumentException(
                "Entry sizes add up to " + entriesTotal.toString()
                + " but totalSize is " + manifest.totalSize.toString()
            );
        }
        if (manifest.kind === VaultSpec.KIND_FILE && manifest.entries.length !== 1) {
            throw new IllegalArgumentException("A file vault must have exactly one entry");
        }

        let boolean[] seen = [];
        for (let integer index = 0; index < manifest.pieces.length; index = index + 1) {
            seen.push(false);
        }
        let integer piecesTotal = 0;
        for (let any item of manifest.pieces) {
            let VaultPiece piece = VaultPiece.fromJson(item, item.index);
            if (piece.index < 0 || piece.index >= manifest.pieceCount) {
                throw new IllegalArgumentException(
                    "Manifest piece index out of range: " + piece.index.toString()
                );
            }
            if (seen[piece.index]) {
                throw new IllegalArgumentException(
                    "Manifest lists piece " + piece.index.toString() + " more than once"
                );
            }
            seen[piece.index] = true;
            piecesTotal = piecesTotal + piece.length;
        }
        if (piecesTotal !== manifest.totalSize) {
            throw new IllegalArgumentException(
                "Piece lengths add up to " + piecesTotal.toString()
                + " but totalSize is " + manifest.totalSize.toString()
            );
        }

        let integer expectedPieceSize = JsonManifestCodec.computePieceSize(
            manifest.totalSize,
            manifest.pieceCount
        );
        if (expectedPieceSize !== manifest.pieceSize) {
            throw new IllegalArgumentException("Manifest pieceSize does not match totalSize");
        }

        VaultBytes.fromHex(manifest.salt, "manifest salt");
        VaultBytes.fromHex(manifest.nonce, "manifest nonce");
        VaultBytes.fromHex(manifest.keyCheck, "manifest keyCheck");
        VaultBytes.fromHex(manifest.mac, "manifest mac");
    }

    public static integer computePieceSize(integer totalSize, integer pieceCount) {
        if (totalSize === 0) {
            return 0;
        }
        return Math.floor((totalSize + pieceCount - 1) / pieceCount);
    }

    public static integer pieceLengthAt(
        integer totalSize,
        integer pieceSize,
        integer index
    ) {
        let integer start = index * pieceSize;
        if (start >= totalSize) {
            return 0;
        }
        let integer remaining = totalSize - start;
        return remaining < pieceSize ? remaining : pieceSize;
    }
}
