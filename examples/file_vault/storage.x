// Bounded-memory readers/writers across one file or a whole folder.
//
// A vault treats its entries as one logical byte stream. That keeps the
// piece format identical for a single file and a folder, and lets a file
// span piece boundaries without buffering the whole thing.

import System.io.FileSystem
import types.{ChunkReader, ChunkWriter, VaultEntry, VaultPaths, VaultSpec}

export class VaultStreamReader implements ChunkReader {
    private VaultEntry[] entries;
    private string root;
    private integer entryIndex = 0;
    private integer entryOffset = 0;
    private integer totalRead = 0;

    public VaultStreamReader(VaultEntry[] entries, string root) {
        this.entries = entries;
        this.root = root;
    }

    public integer[] read(integer length) {
        if (length < 0) {
            throw new IllegalArgumentException("Cannot read a negative number of bytes");
        }

        let integer[] output = [];
        while (output.length < length) {
            if (this.entryIndex >= this.entries.length) {
                throw new FileSystemException(
                    "Unexpected end of vault input after " + this.totalRead.toString() + " bytes"
                );
            }

            let VaultEntry entry = this.entries[this.entryIndex];
            let integer remaining = entry.size - this.entryOffset;
            if (remaining <= 0) {
                this.entryIndex = this.entryIndex + 1;
                this.entryOffset = 0;
                continue;
            }

            let integer take = length - output.length;
            if (take > remaining) {
                take = remaining;
            }

            let string path = VaultPaths.join(this.root, entry.path);
            let integer[] chunk = FileSystem.readBytes(path, this.entryOffset, take);
            if (chunk.length !== take) {
                throw new FileSystemException(
                    "Entry '" + entry.path + "' ended early at byte "
                    + this.entryOffset.toString()
                );
            }

            output = output.concat(chunk);
            this.entryOffset = this.entryOffset + take;
            this.totalRead = this.totalRead + take;
            if (this.entryOffset >= entry.size) {
                this.entryIndex = this.entryIndex + 1;
                this.entryOffset = 0;
            }
        }
        return output;
    }

    public integer bytesRead() {
        return this.totalRead;
    }
}

// Random-access reader: maps an absolute logical offset to the owning entry
// so independent piece workers can read their slice without sharing a
// cursor. One reader per worker keeps concurrent piece encryption safe.
export class VaultRandomReader {
    private VaultEntry[] entries;
    private string root;

    public VaultRandomReader(VaultEntry[] entries, string root) {
        this.entries = entries;
        this.root = root;
    }

    public integer[] readAt(integer offset, integer length) {
        if (offset < 0) {
            throw new IllegalArgumentException("Cannot read at a negative offset");
        }
        if (length < 0) {
            throw new IllegalArgumentException("Cannot read a negative number of bytes");
        }

        let integer[] output = [];
        let integer position = offset;
        let integer remaining = length;
        let integer cursor = 0;

        for (let VaultEntry entry of this.entries) {
            if (remaining === 0) {
                break;
            }
            let integer entryEnd = cursor + entry.size;
            if (position >= entryEnd) {
                cursor = entryEnd;
                continue;
            }

            let integer localStart = position - cursor;
            let integer take = entry.size - localStart;
            if (take > remaining) {
                take = remaining;
            }

            let string path = VaultPaths.join(this.root, entry.path);
            let integer[] chunk = FileSystem.readBytes(path, localStart, take);
            if (chunk.length !== take) {
                throw new FileSystemException(
                    "Entry '" + entry.path + "' ended early at byte "
                    + localStart.toString()
                );
            }

            output = output.concat(chunk);
            position = position + take;
            remaining = remaining - take;
            cursor = entryEnd;
        }

        if (remaining !== 0) {
            throw new FileSystemException(
                "Read past the end of the vault input by " + remaining.toString() + " bytes"
            );
        }
        return output;
    }
}

export class VaultStreamWriter implements ChunkWriter {
    private VaultEntry[] entries;
    private string root;
    private string kind;
    private string fileOutput;
    private integer entryIndex = 0;
    private integer entryOffset = 0;
    private integer totalWritten = 0;

    public VaultStreamWriter(
        VaultEntry[] entries,
        string root,
        string kind,
        string fileOutput
    ) {
        this.entries = entries;
        this.root = root;
        this.kind = kind;
        this.fileOutput = fileOutput;
        this.prepare();
    }

    private void prepare() {
        if (this.kind === VaultSpec.KIND_FILE) {
            if (this.entries.length !== 1) {
                throw new IllegalArgumentException(
                    "A file vault must have exactly one entry"
                );
            }
            FileSystem.writeBytes(this.fileOutput, []);
        } else {
            for (let VaultEntry entry of this.entries) {
                VaultPaths.validateRelative(entry.path, "Manifest entry");
                let string target = VaultPaths.join(this.root, entry.path);
                FileSystem.createDirectory(VaultPaths.directoryOf(target));
                FileSystem.writeBytes(target, []);
            }
        }
    }

    private string targetPath(VaultEntry entry) {
        if (this.kind === VaultSpec.KIND_FILE) {
            return this.fileOutput;
        }
        return VaultPaths.join(this.root, entry.path);
    }

    public void write(integer[] bytes) {
        let integer position = 0;
        while (position < bytes.length) {
            if (this.entryIndex >= this.entries.length) {
                throw new FileSystemException(
                    "Vault contains more data than its manifest describes"
                );
            }

            let VaultEntry entry = this.entries[this.entryIndex];
            let integer remaining = entry.size - this.entryOffset;
            if (remaining <= 0) {
                this.entryIndex = this.entryIndex + 1;
                this.entryOffset = 0;
                continue;
            }

            let integer take = bytes.length - position;
            if (take > remaining) {
                take = remaining;
            }

            let integer[] slice = bytes.slice(position, position + take);
            FileSystem.appendBytes(this.targetPath(entry), slice);
            position = position + take;
            this.entryOffset = this.entryOffset + take;
            this.totalWritten = this.totalWritten + take;

            if (this.entryOffset >= entry.size) {
                this.entryIndex = this.entryIndex + 1;
                this.entryOffset = 0;
            }
        }
    }

    public void finish() {
        let integer expected = 0;
        for (let VaultEntry entry of this.entries) {
            expected = expected + entry.size;
        }
        if (this.totalWritten !== expected) {
            throw new FileSystemException(
                "Wrote " + this.totalWritten.toString() + " bytes but the manifest says "
                + expected.toString()
            );
        }
    }

    public integer bytesWritten() {
        return this.totalWritten;
    }

    public void cleanup() {
        if (this.kind === VaultSpec.KIND_FILE) {
            if (FileSystem.exists(this.fileOutput)) {
                FileSystem.deleteFile(this.fileOutput);
            }
        } else {
            VaultPaths.removeTree(this.root);
        }
    }
}
