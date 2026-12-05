// Command-line front end for the X File Vault.
//
// This is the only module that knows about flags, prompts, progress, and
// user-facing messages. The crypto/manifest/storage/folder modules stay
// reusable and testable on their own.

import System.io.FileSystem
import System.io.Console
import System.process.Environment
import System.utils.Math
import System.concurrent.Thread
import types.{
    CommandHandler,
    MergeOptions,
    PasswordProvider,
    ProgressListener,
    SplitOptions,
    VaultBytes,
    VaultDisplay,
    VaultEntry,
    VaultPaths,
    VaultPiece,
    VaultScan,
    VaultSpec
}
import crypto.VaultCrypto
import folder.FolderScanner
import manifest.JsonManifestCodec
import storage.{VaultRandomReader, VaultStreamReader, VaultStreamWriter}

export class ConsoleProgress implements ProgressListener {
    private boolean quiet;
    private integer lastPercent = -1;

    public ConsoleProgress(boolean quiet) {
        this.quiet = quiet;
    }

    public void reset() {
        this.lastPercent = -1;
    }

    public void report(string phase, integer done, integer total) {
        if (!this.quiet) {
            let integer percent = 100;
            if (total > 0) {
                percent = Math.floor(done * 100 / total);
            }
            if (percent > 100) {
                percent = 100;
            }
            if (percent !== this.lastPercent
                && (this.lastPercent < 0
                    || percent === 100
                    || percent >= this.lastPercent + 5)) {
                this.lastPercent = percent;
                print("  " + phase + " " + percent.toString() + "% ("
                    + VaultDisplay.humanBytes(done) + " / "
                    + VaultDisplay.humanBytes(total) + ")");
            }
        }
    }
}

// One encrypted piece's work. Each worker owns a random-access reader, so
// pieces never share a cursor and can run independently. When the VM gains
// true parallel workers these jobs need no changes.
class SplitJob {
    private VaultEntry[] entries;
    private string root;
    private integer totalSize;
    private integer pieceSize;
    private integer pieceCount;
    private integer chunkSize;
    private string vaultBase;
    private integer[] key;
    private integer[] nonce;
    private ProgressListener progress;

    public SplitJob(
        VaultEntry[] entries,
        string root,
        integer totalSize,
        integer pieceSize,
        integer pieceCount,
        integer chunkSize,
        string vaultBase,
        integer[] key,
        integer[] nonce,
        ProgressListener progress
    ) {
        this.entries = entries;
        this.root = root;
        this.totalSize = totalSize;
        this.pieceSize = pieceSize;
        this.pieceCount = pieceCount;
        this.chunkSize = chunkSize;
        this.vaultBase = vaultBase;
        this.key = key;
        this.nonce = nonce;
        this.progress = progress;
    }

    public VaultPiece piece(integer index) {
        let integer pieceStart = index * this.pieceSize;
        let integer length = JsonManifestCodec.pieceLengthAt(
            this.totalSize,
            this.pieceSize,
            index
        );
        let string piecePath = VaultPaths.pieceFilePath(
            this.vaultBase,
            index,
            this.pieceCount
        );
        let string[] chunkHashes = [];

        if (length === 0) {
            FileSystem.writeBytes(piecePath, []);
        } else {
            let VaultRandomReader reader = new VaultRandomReader(
                this.entries,
                this.root
            );
            let boolean firstWrite = true;
            let integer written = 0;
            while (written < length) {
                let integer take = length - written;
                if (take > this.chunkSize) {
                    take = this.chunkSize;
                }

                let integer[] plain = reader.readAt(pieceStart + written, take);
                let integer[] cipher = VaultCrypto.encrypt(
                    plain,
                    this.key,
                    this.nonce,
                    pieceStart + written
                );

                if (firstWrite) {
                    FileSystem.writeBytes(piecePath, cipher);
                    firstWrite = false;
                } else {
                    FileSystem.appendBytes(piecePath, cipher);
                }

                chunkHashes.push(VaultCrypto.chunkHash(cipher));
                written = written + take;
                this.progress.report("encrypt", pieceStart + written, this.totalSize);
            }
        }

        let string pieceTag = VaultCrypto.tag(this.key, chunkHashes.join(""));
        return new VaultPiece(
            index,
            VaultPaths.baseNameOf(piecePath),
            length,
            pieceTag
        );
    }
}

VaultPiece function splitPieceWorker(SplitJob job, integer index) {
    return job.piece(index);
}

export class CliPasswordProvider implements PasswordProvider {
    private any password;
    private any passwordEnv;
    private boolean quiet;

    public CliPasswordProvider(any password, any passwordEnv, boolean quiet) {
        this.password = password;
        this.passwordEnv = passwordEnv;
        this.quiet = quiet;
    }

    public string resolve(boolean confirm, boolean quiet) {
        if (this.password !== null && this.passwordEnv !== null) {
            throw new IllegalArgumentException(
                "Use either --password or --password-env, not both"
            );
        }

        if (this.password !== null) {
            let string text = this.password;
            if (text.length === 0) {
                throw new IllegalArgumentException("Password must not be empty");
            }
            if (!this.quiet) {
                print("warning: --password is visible in shell history; "
                    + "prefer --password-env NAME");
            }
            return text;
        }

        if (this.passwordEnv !== null) {
            let string name = this.passwordEnv;
            if (!Environment.has(name)) {
                throw new IllegalArgumentException(
                    "Password environment variable is not set: " + name
                );
            }
            let any values = Environment.all();
            let any value = values[name];
            if (typeOf(value) !== "string" || value.length === 0) {
                throw new IllegalArgumentException(
                    "Password environment variable is empty: " + name
                );
            }
            return value;
        }

        let string first = Console.input("Password: ");
        if (first.length === 0) {
            throw new IllegalArgumentException("Password must not be empty");
        }
        if (confirm) {
            let string second = Console.input("Confirm password: ");
            if (first !== second) {
                throw new IllegalArgumentException("Passwords do not match");
            }
        }
        return first;
    }
}

export class VaultCli implements CommandHandler {
    private JsonManifestCodec codec = new JsonManifestCodec();

    public integer run(string[] args) {
        if (args.length === 0) {
            this.printUsage();
            return 2;
        }

        let string command = args[0];
        try {
            if (command === VaultSpec.COMMAND_SPLIT) {
                return this.split(args);
            }
            if (command === VaultSpec.COMMAND_MERGE) {
                return this.merge(args);
            }
            if (command === VaultSpec.COMMAND_INFO) {
                return this.info(args);
            }
            if (command === VaultSpec.COMMAND_HELP
                || command === "--help"
                || command === "-h") {
                this.printUsage();
                return 0;
            }
            if (command === VaultSpec.COMMAND_VERSION
                || command === "--version") {
                print(VaultDisplay.VERSION);
                return 0;
            }

            throw new IllegalArgumentException("Unknown command: " + command);
        }
        catch (Exception error) {
            print("");
            print("x-vault: " + error.name + ": " + error.message);
            return 1;
        }
    }

    private integer split(string[] args) {
        let SplitOptions options = this.parseSplitOptions(args, 1);

        if (options.help) {
            this.printSplitHelp();
            return 0;
        }
        if (options.positionals.length === 0) {
            throw new IllegalArgumentException("'split' needs an input file or folder");
        }
        if (options.positionals.length > 1) {
            throw new IllegalArgumentException(
                "'split' takes exactly one input, got "
                + options.positionals.length.toString()
            );
        }

        let string input = options.positionals[0];
        if (!FileSystem.exists(input)) {
            throw new FileSystemException("Input does not exist: " + input);
        }

        let string kind = VaultSpec.KIND_FILE;
        let VaultEntry[] entries = [];
        let string[] directories = [];
        let string root = "";

        if (FileSystem.isDirectory(input)) {
            kind = VaultSpec.KIND_FOLDER;
            let VaultScan scan = FolderScanner.scan(input);
            entries = scan.files;
            directories = scan.directories;
            root = input;
        } else if (FileSystem.isFile(input)) {
            entries.push(new VaultEntry(VaultPaths.baseNameOf(input), FileSystem.size(input)));
            root = VaultPaths.directoryOf(input);
        } else {
            throw new FileSystemException(
                "Input is neither a regular file nor a folder: " + input
            );
        }

        let integer totalSize = 0;
        for (let VaultEntry entry of entries) {
            totalSize = totalSize + entry.size;
        }

        this.validatePieceCount(options.pieces);
        this.validateChunkSize(options.chunk);
        this.validateIterations(options.iterations);
        this.validateWorkers(options.workers);
        this.validateShredPasses(options.shredPasses);

        let PasswordProvider provider = new CliPasswordProvider(
            options.password,
            options.passwordEnv,
            options.quiet
        );
        let string password = provider.resolve(true, options.quiet);
        let string outputDirectory = options.out === null
            ? VaultPaths.directoryOf(input)
            : options.out;
        FileSystem.createDirectory(outputDirectory);

        let string originalName = VaultPaths.baseNameOf(input);
        if (originalName.length === 0 || originalName === ".") {
            originalName = "vault";
        }
        let string vaultBase = VaultPaths.join(
            outputDirectory,
            originalName + ".xvault"
        );
        let string manifestPath = vaultBase + ".json";
        let integer pieceSize = JsonManifestCodec.computePieceSize(
            totalSize,
            options.pieces
        );

        if (!options.overwrite) {
            this.refuseExistingFiles(vaultBase, manifestPath, options.pieces);
        }

        let integer[] salt = VaultCrypto.randomBytes(16);
        let integer[] nonce = VaultCrypto.randomBytes(16);
        let integer[] key = VaultCrypto.deriveKey(password, salt, options.iterations);
        let string keyCheck = VaultCrypto.keyCheck(key);

        if (!options.quiet) {
            print("X File Vault - split");
            print("  input:      " + input);
            print("  kind:       " + kind);
            print("  entries:    " + entries.length.toString());
            print("  size:       " + VaultDisplay.humanBytes(totalSize)
                + " (" + totalSize.toString() + " bytes)");
            print("  pieces:     " + options.pieces.toString()
                + " x " + VaultDisplay.humanBytes(pieceSize));
            print("  chunk size: " + VaultDisplay.humanBytes(options.chunk));
            print("  cipher:     " + VaultSpec.CIPHER_NAME);
            print("  kdf:        " + VaultSpec.KDF_NAME
                + " (" + options.iterations.toString() + " iterations)");
            print("  output:     " + outputDirectory);
        }

        let ConsoleProgress progress = new ConsoleProgress(options.quiet);
        let SplitJob job = new SplitJob(
            entries,
            root,
            totalSize,
            pieceSize,
            options.pieces,
            options.chunk,
            vaultBase,
            key,
            nonce,
            progress
        );
        let VaultPiece[] pieces = [];
        let ThreadHandle[] handles = [];

        // Pieces are independent, so hand each one to a worker and join the
        // batch in order. The runtime's worker model is eager/serialized
        // (see README), but the job split is what true parallelism needs.
        for (let integer index = 0; index < options.pieces; index = index + 1) {
            handles.push(Thread.start(splitPieceWorker, [job, index]));
            if (handles.length >= options.workers) {
                for (let ThreadHandle handle of handles) {
                    let VaultPiece piece = handle.join();
                    pieces.push(piece);
                }
                handles = [];
            }
        }
        for (let ThreadHandle handle of handles) {
            let VaultPiece piece = handle.join();
            pieces.push(piece);
        }

        let integer covered = 0;
        for (let VaultPiece piece of pieces) {
            covered = covered + piece.length;
        }
        if (covered !== totalSize) {
            throw new FileSystemException(
                "Covered " + covered.toString()
                + " bytes but the input describes " + totalSize.toString()
            );
        }

        let any manifest = this.codec.create(
            kind,
            options.iterations,
            VaultBytes.toHex(salt),
            VaultBytes.toHex(nonce),
            options.pieces,
            pieceSize,
            totalSize,
            options.chunk,
            originalName,
            keyCheck,
            entries,
            directories,
            pieces
        );
        manifest.mac = VaultCrypto.tag(key, this.codec.canonical(manifest));
        this.codec.write(manifestPath, manifest);

        if (!options.quiet) {
            print("");
            print("Created " + options.pieces.toString() + " encrypted piece(s).");
            print("  manifest: " + manifestPath);
            print("Keep the password safe: without it the vault cannot be opened.");
        }

        if (options.shred) {
            try {
                this.shredOriginal(
                    input,
                    kind,
                    root,
                    entries,
                    directories,
                    options.shredPasses,
                    options.quiet
                );
            }
            catch (Exception error) {
                print("");
                print("x-vault: warning: the vault was written, but shredding "
                    + "the original failed: " + error.message);
                return 1;
            }
        }
        return 0;
    }

    // Overwrite every byte of the original input with random data, then
    // unlink it. This is best-effort secure deletion: filesystems with
    // copy-on-write, journaling, snapshots, or SSD wear-levelling may still
    // retain old blocks, so treat the vault as the authoritative copy.
    private void shredOriginal(
        string input,
        string kind,
        string root,
        VaultEntry[] entries,
        string[] directories,
        integer passes,
        boolean quiet
    ) {
        if (kind === VaultSpec.KIND_FILE) {
            this.shredFile(input, passes);
        } else {
            for (let VaultEntry entry of entries) {
                this.shredFile(VaultPaths.join(root, entry.path), passes);
            }
            let integer index = directories.length - 1;
            while (index >= 0) {
                FileSystem.deleteDirectory(
                    VaultPaths.join(root, directories[index])
                );
                index = index - 1;
            }
            if (root !== "." && root !== "/") {
                FileSystem.deleteDirectory(root);
            }
        }

        if (!quiet) {
            print("");
            print("Shredded and removed the original " + kind + ": " + input);
            print("  passes: " + passes.toString()
                + " x " + VaultDisplay.humanBytes(VaultSpec.SHRED_CHUNK_SIZE)
                + " random-byte chunks");
        }
    }

    private void shredFile(string path, integer passes) {
        if (!FileSystem.exists(path)) {
            return;
        }
        let integer size = FileSystem.size(path);
        for (let integer pass = 0; pass < passes; pass = pass + 1) {
            let integer offset = 0;
            while (offset < size) {
                let integer length = VaultSpec.SHRED_CHUNK_SIZE;
                if (offset + length > size) {
                    length = size - offset;
                }
                FileSystem.overwriteBytes(
                    path,
                    offset,
                    VaultCrypto.randomBytes(length)
                );
                offset = offset + length;
            }
        }
        FileSystem.deleteFile(path);
    }

    private integer merge(string[] args) {
        let MergeOptions options = this.parseMergeOptions(args, 1);

        if (options.help) {
            this.printMergeHelp();
            return 0;
        }
        if (options.positionals.length === 0) {
            throw new IllegalArgumentException("'merge' needs a manifest file");
        }
        if (options.positionals.length > 1) {
            throw new IllegalArgumentException(
                "'merge' takes exactly one manifest, got "
                + options.positionals.length.toString()
            );
        }

        let string manifestPath = options.positionals[0];
        let any manifest = this.codec.read(manifestPath);
        let VaultEntry[] entries = this.codec.entries(manifest);
        let VaultPiece[] pieces = this.codec.pieces(manifest);
        let string kind = manifest.kind;
        let integer iterations = manifest.iterations;
        let integer chunkSize = manifest.chunkSize;
        let integer totalSize = manifest.totalSize;
        let string[] directories = [];

        for (let any item of manifest.directories) {
            if (typeOf(item) !== "string") {
                throw new IllegalArgumentException("Manifest directory is not a string");
            }
            VaultPaths.validateRelative(item, "Manifest directory");
            directories.push(item);
        }

        this.validateIterations(iterations);
        this.validateChunkSize(chunkSize);

        let PasswordProvider provider = new CliPasswordProvider(
            options.password,
            options.passwordEnv,
            options.quiet
        );
        let string password = provider.resolve(false, options.quiet);
        let integer[] salt = VaultBytes.fromHex(manifest.salt, "manifest salt");
        let integer[] nonce = VaultBytes.fromHex(manifest.nonce, "manifest nonce");
        let integer[] key = VaultCrypto.deriveKey(password, salt, iterations);
        let string expectedKeyCheck = VaultCrypto.keyCheck(key);
        if (expectedKeyCheck !== manifest.keyCheck) {
            throw new IllegalArgumentException(
                "Wrong password (or the manifest was modified)"
            );
        }

        let string expectedMac = VaultCrypto.tag(
            key,
            this.codec.canonical(manifest)
        );
        if (expectedMac !== manifest.mac) {
            throw new IllegalArgumentException(
                "Manifest authentication failed: the vault has been modified"
            );
        }

        let string manifestDirectory = VaultPaths.directoryOf(manifestPath);
        let string outputPath = options.output === null
            ? VaultPaths.join(manifestDirectory, manifest.originalName)
            : options.output;

        if (FileSystem.exists(outputPath)) {
            if (!options.overwrite) {
                throw new FileSystemException(
                    "Output already exists, pass --overwrite to replace it: "
                    + outputPath
                );
            }
            VaultPaths.removeTree(outputPath);
        }

        if (kind === VaultSpec.KIND_FILE) {
            FileSystem.createDirectory(VaultPaths.directoryOf(outputPath));
        } else {
            FileSystem.createDirectory(outputPath);
            for (let string directory of directories) {
                FileSystem.createDirectory(VaultPaths.join(outputPath, directory));
            }
        }

        if (!options.quiet) {
            print("X File Vault - merge");
            print("  manifest: " + manifestPath);
            print("  kind:     " + kind);
            print("  output:   " + outputPath);
            print("  entries:  " + entries.length.toString());
            print("  size:     " + VaultDisplay.humanBytes(totalSize)
                + " (" + totalSize.toString() + " bytes)");
            print("  pieces:   " + pieces.length.toString());
        }

        let ConsoleProgress progress = new ConsoleProgress(options.quiet);
        let integer pieceOffset = 0;

        try {
            let VaultStreamWriter writer = new VaultStreamWriter(
                entries,
                outputPath,
                kind,
                outputPath
            );

            for (let VaultPiece piece of pieces) {
                let string piecePath = VaultPaths.join(
                    manifestDirectory,
                    piece.file
                );
                if (!FileSystem.exists(piecePath)) {
                    throw new FileSystemException("Missing piece file: " + piecePath);
                }
                let integer actualSize = FileSystem.size(piecePath);
                if (actualSize !== piece.length) {
                    throw new FileSystemException(
                        "Piece " + piece.index.toString() + " has "
                        + actualSize.toString() + " bytes but the manifest says "
                        + piece.length.toString()
                    );
                }

                let integer local = 0;
                let string[] chunkHashes = [];
                while (local < piece.length) {
                    let integer take = piece.length - local;
                    if (take > chunkSize) {
                        take = chunkSize;
                    }

                    let integer[] cipher = FileSystem.readBytes(piecePath, local, take);
                    if (cipher.length !== take) {
                        throw new FileSystemException(
                            "Piece " + piece.index.toString()
                            + " is truncated at byte " + local.toString()
                        );
                    }

                    chunkHashes.push(VaultCrypto.chunkHash(cipher));
                    let integer[] plain = VaultCrypto.decrypt(
                        cipher,
                        key,
                        nonce,
                        pieceOffset + local
                    );
                    writer.write(plain);

                    local = local + take;
                    progress.report("decrypt", pieceOffset + local, totalSize);
                }

                let string expectedTag = VaultCrypto.tag(
                    key,
                    chunkHashes.join("")
                );
                if (expectedTag !== piece.tag) {
                    throw new FileSystemException(
                        "Piece " + piece.index.toString()
                        + " failed its integrity check"
                    );
                }

                pieceOffset = pieceOffset + piece.length;
            }

            writer.finish();
        }
        catch (Exception error) {
            if (kind === VaultSpec.KIND_FILE) {
                if (FileSystem.exists(outputPath)) {
                    FileSystem.deleteFile(outputPath);
                }
            } else {
                VaultPaths.removeTree(outputPath);
            }
            throw error;
        }

        if (!options.quiet) {
            print("");
            print("Restored " + VaultDisplay.humanBytes(totalSize)
                + " to " + outputPath);
        }
        return 0;
    }

    private integer info(string[] args) {
        if (args.length !== 2) {
            throw new IllegalArgumentException("'info' takes exactly one manifest file");
        }

        let string manifestPath = args[1];
        let any manifest = this.codec.read(manifestPath);
        let VaultEntry[] entries = this.codec.entries(manifest);
        let VaultPiece[] pieces = this.codec.pieces(manifest);

        print("X File Vault manifest");
        print("  path:         " + manifestPath);
        print("  format:       " + manifest.format + " v"
            + manifest.version.toString());
        print("  kind:         " + manifest.kind);
        print("  cipher:       " + manifest.cipher);
        print("  kdf:          " + manifest.kdf + " ("
            + manifest.iterations.toString() + " iterations)");
        print("  original:     " + manifest.originalName);
        print("  totalSize:    " + VaultDisplay.humanBytes(manifest.totalSize)
            + " (" + manifest.totalSize.toString() + " bytes)");
        print("  entries:      " + entries.length.toString());
        print("  directories:  " + manifest.directories.length.toString());
        print("  pieces:       " + pieces.length.toString()
            + " / " + manifest.pieceCount.toString());
        print("  pieceSize:    " + VaultDisplay.humanBytes(manifest.pieceSize));
        print("  chunkSize:    " + VaultDisplay.humanBytes(manifest.chunkSize));
        print("  salt:         " + manifest.salt);
        print("  nonce:        " + manifest.nonce);

        for (let VaultEntry entry of entries) {
            print("    entry " + entry.path
                + " (" + VaultDisplay.humanBytes(entry.size) + ")");
        }
        for (let VaultPiece piece of pieces) {
            print("    [" + piece.index.toString() + "] " + piece.file
                + " (" + VaultDisplay.humanBytes(piece.length)
                + ", tag " + piece.tag.substring(0, 12) + "...)");
        }
        return 0;
    }

    private SplitOptions parseSplitOptions(string[] args, integer start) {
        let SplitOptions options = new SplitOptions();
        let integer index = start;
        let boolean literal = false;

        while (index < args.length) {
            let string arg = args[index];

            if (literal) {
                options.positionals.push(arg);
                index = index + 1;
                continue;
            }
            if (arg === "--") {
                literal = true;
                index = index + 1;
                continue;
            }
            if (arg === "--help" || arg === "-h") {
                options.help = true;
                index = index + 1;
                continue;
            }
            if (arg === "--overwrite") {
                options.overwrite = true;
                index = index + 1;
                continue;
            }
            if (arg === "--quiet" || arg === "-q") {
                options.quiet = true;
                index = index + 1;
                continue;
            }

            if (arg === "--pieces" || arg === "-n") {
                options.pieces = this.integerOptionValue(args, index, arg, "pieces");
                index = index + 2;
                continue;
            }
            if (arg.startsWith("--pieces=")) {
                options.pieces = this.parseIntOption(
                    this.inlineValue(arg, "--pieces"),
                    "--pieces"
                );
                index = index + 1;
                continue;
            }

            if (arg === "--password" || arg === "-p") {
                options.password = this.stringOption(args, index, arg, "password");
                index = index + 2;
                continue;
            }
            if (arg.startsWith("--password=")) {
                options.password = this.inlineValue(arg, "--password");
                index = index + 1;
                continue;
            }
            if (arg === "--password-env") {
                options.passwordEnv = this.stringOption(
                    args,
                    index,
                    arg,
                    "password-env"
                );
                index = index + 2;
                continue;
            }
            if (arg.startsWith("--password-env=")) {
                options.passwordEnv = this.inlineValue(arg, "--password-env");
                index = index + 1;
                continue;
            }

            if (arg === "--out" || arg === "-o") {
                options.out = this.stringOption(args, index, arg, "out");
                index = index + 2;
                continue;
            }
            if (arg.startsWith("--out=")) {
                options.out = this.inlineValue(arg, "--out");
                index = index + 1;
                continue;
            }

            if (arg === "--chunk" || arg === "-c") {
                options.chunk = this.integerOptionValue(args, index, arg, "chunk");
                index = index + 2;
                continue;
            }
            if (arg.startsWith("--chunk=")) {
                options.chunk = this.parseIntOption(
                    this.inlineValue(arg, "--chunk"),
                    "--chunk"
                );
                index = index + 1;
                continue;
            }

            if (arg === "--iterations" || arg === "-i") {
                options.iterations = this.integerOptionValue(
                    args,
                    index,
                    arg,
                    "iterations"
                );
                index = index + 2;
                continue;
            }
            if (arg.startsWith("--iterations=")) {
                options.iterations = this.parseIntOption(
                    this.inlineValue(arg, "--iterations"),
                    "--iterations"
                );
                index = index + 1;
                continue;
            }

            if (arg === "--workers" || arg === "-w") {
                options.workers = this.integerOptionValue(
                    args,
                    index,
                    arg,
                    "workers"
                );
                index = index + 2;
                continue;
            }
            if (arg.startsWith("--workers=")) {
                options.workers = this.parseIntOption(
                    this.inlineValue(arg, "--workers"),
                    "--workers"
                );
                index = index + 1;
                continue;
            }

            if (arg === "--shred") {
                options.shred = true;
                index = index + 1;
                continue;
            }
            if (arg === "--shred-passes") {
                options.shredPasses = this.integerOptionValue(
                    args,
                    index,
                    arg,
                    "shred-passes"
                );
                index = index + 2;
                continue;
            }
            if (arg.startsWith("--shred-passes=")) {
                options.shredPasses = this.parseIntOption(
                    this.inlineValue(arg, "--shred-passes"),
                    "--shred-passes"
                );
                index = index + 1;
                continue;
            }

            if (arg.startsWith("-")) {
                throw new IllegalArgumentException("Unknown option for split: " + arg);
            }

            options.positionals.push(arg);
            index = index + 1;
        }
        return options;
    }

    private MergeOptions parseMergeOptions(string[] args, integer start) {
        let MergeOptions options = new MergeOptions();
        let integer index = start;
        let boolean literal = false;

        while (index < args.length) {
            let string arg = args[index];

            if (literal) {
                options.positionals.push(arg);
                index = index + 1;
                continue;
            }
            if (arg === "--") {
                literal = true;
                index = index + 1;
                continue;
            }
            if (arg === "--help" || arg === "-h") {
                options.help = true;
                index = index + 1;
                continue;
            }
            if (arg === "--overwrite") {
                options.overwrite = true;
                index = index + 1;
                continue;
            }
            if (arg === "--quiet" || arg === "-q") {
                options.quiet = true;
                index = index + 1;
                continue;
            }

            if (arg === "--password" || arg === "-p") {
                options.password = this.stringOption(args, index, arg, "password");
                index = index + 2;
                continue;
            }
            if (arg.startsWith("--password=")) {
                options.password = this.inlineValue(arg, "--password");
                index = index + 1;
                continue;
            }
            if (arg === "--password-env") {
                options.passwordEnv = this.stringOption(
                    args,
                    index,
                    arg,
                    "password-env"
                );
                index = index + 2;
                continue;
            }
            if (arg.startsWith("--password-env=")) {
                options.passwordEnv = this.inlineValue(arg, "--password-env");
                index = index + 1;
                continue;
            }

            if (arg === "--output" || arg === "--out" || arg === "-o") {
                options.output = this.stringOption(args, index, arg, "output");
                index = index + 2;
                continue;
            }
            if (arg.startsWith("--output=")) {
                options.output = this.inlineValue(arg, "--output");
                index = index + 1;
                continue;
            }
            if (arg.startsWith("--out=")) {
                options.output = this.inlineValue(arg, "--out");
                index = index + 1;
                continue;
            }

            if (arg.startsWith("-")) {
                throw new IllegalArgumentException("Unknown option for merge: " + arg);
            }

            options.positionals.push(arg);
            index = index + 1;
        }
        return options;
    }

    private integer integerOptionValue(
        string[] args,
        integer index,
        string option,
        string label
    ) {
        if (index + 1 >= args.length) {
            throw new IllegalArgumentException("Missing value for " + option);
        }
        return this.parseIntOption(args[index + 1], label);
    }

    private integer parseIntOption(string text, string label) {
        let integer value = parseInt(text);
        if (value.toString() !== text.trim()
            && text.trim() !== "+" + value.toString()) {
            throw new IllegalArgumentException(
                "Option " + label + " expects an integer, got '" + text + "'"
            );
        }
        return value;
    }

    private string stringOption(
        string[] args,
        integer index,
        string option,
        string label
    ) {
        if (index + 1 >= args.length) {
            throw new IllegalArgumentException("Missing value for " + option);
        }
        let string value = args[index + 1];
        if (value.length === 0) {
            throw new IllegalArgumentException("Option " + label + " must not be empty");
        }
        return value;
    }

    private string inlineValue(string argument, string option) {
        return argument.substring(option.length + 1);
    }

    private void validatePieceCount(integer pieces) {
        if (pieces < 1) {
            throw new IllegalArgumentException("pieces must be at least 1");
        }
        if (pieces > VaultSpec.MAX_PIECES) {
            throw new IllegalArgumentException(
                "pieces must not exceed " + VaultSpec.MAX_PIECES.toString()
            );
        }
    }

    private void validateChunkSize(integer chunkSize) {
        if (chunkSize < VaultSpec.MIN_CHUNK_SIZE
            || chunkSize > VaultSpec.MAX_CHUNK_SIZE) {
            throw new IllegalArgumentException(
                "chunk size must be between " + VaultSpec.MIN_CHUNK_SIZE.toString()
                + " and " + VaultSpec.MAX_CHUNK_SIZE.toString() + " bytes"
            );
        }
    }

    private void validateIterations(integer iterations) {
        if (iterations < VaultSpec.MIN_ITERATIONS
            || iterations > VaultSpec.MAX_ITERATIONS) {
            throw new IllegalArgumentException(
                "iterations must be between " + VaultSpec.MIN_ITERATIONS.toString()
                + " and " + VaultSpec.MAX_ITERATIONS.toString()
            );
        }
    }

    private void validateWorkers(integer workers) {
        if (workers < 1 || workers > VaultSpec.MAX_WORKERS) {
            throw new IllegalArgumentException(
                "workers must be between 1 and "
                + VaultSpec.MAX_WORKERS.toString()
            );
        }
    }

    private void validateShredPasses(integer passes) {
        if (passes < 1 || passes > VaultSpec.MAX_SHRED_PASSES) {
            throw new IllegalArgumentException(
                "shred passes must be between 1 and "
                + VaultSpec.MAX_SHRED_PASSES.toString()
            );
        }
    }

    private void refuseExistingFiles(
        string vaultBase,
        string manifestPath,
        integer pieces
    ) {
        if (FileSystem.exists(manifestPath)) {
            throw new FileSystemException(
                "Manifest already exists, pass --overwrite to replace it: "
                + manifestPath
            );
        }
        for (let integer index = 0; index < pieces; index = index + 1) {
            let string piecePath = VaultPaths.pieceFilePath(
                vaultBase,
                index,
                pieces
            );
            if (FileSystem.exists(piecePath)) {
                throw new FileSystemException(
                    "Piece already exists, pass --overwrite to replace it: "
                    + piecePath
                );
            }
        }
    }

    private void printUsage() {
        print(VaultDisplay.VERSION + " - stream-encrypt a file or folder into pieces");
        print("");
        print("Usage:");
        print("  x run examples/file_vault/file_vault.x split <file|folder> [options]");
        print("  x run examples/file_vault/file_vault.x merge <manifest> [options]");
        print("  x run examples/file_vault/file_vault.x info <manifest>");
        print("");
        print("Commands:");
        print("  split    Encrypt a file or folder into N pieces plus a manifest");
        print("  merge    Verify the pieces and restore the original");
        print("  info     Print a manifest summary without decrypting");
        print("  help     Show this help");
        print("  version  Show the program version");
        print("");
        print("Run 'split --help' or 'merge --help' for the options.");
    }

    private void printSplitHelp() {
        print("Usage: x-vault split <file|folder> [options]");
        print("");
        print("Options:");
        print("  -n, --pieces <n>          Number of pieces (default "
            + VaultSpec.DEFAULT_PIECES.toString() + ")");
        print("  -p, --password <text>     Password (prompted and confirmed when omitted)");
        print("      --password-env <name> Read the password from an environment variable");
        print("  -o, --out <directory>     Where to write the pieces (default: input directory)");
        print("  -c, --chunk <bytes>       I/O chunk size, "
            + VaultSpec.MIN_CHUNK_SIZE.toString() + ".."
            + VaultSpec.MAX_CHUNK_SIZE.toString()
            + " (default " + VaultSpec.DEFAULT_CHUNK_SIZE.toString() + ")");
        print("  -i, --iterations <n>      PBKDF2 iterations (default "
            + VaultSpec.DEFAULT_ITERATIONS.toString() + ")");
        print("  -w, --workers <n>         Concurrent piece workers (default "
            + VaultSpec.DEFAULT_WORKERS.toString() + ")");
        print("      --shred               After the vault is written, overwrite and delete the original");
        print("      --shred-passes <n>    Random-byte overwrite passes for --shred (default "
            + VaultSpec.DEFAULT_SHRED_PASSES.toString() + ", max "
            + VaultSpec.MAX_SHRED_PASSES.toString() + ")");
        print("      --overwrite           Replace existing piece/manifest files");
        print("  -q, --quiet               Do not print progress");
        print("  -h, --help                Show this help");
        print("");
        print("The manifest is written next to the pieces as <name>.xvault.json.");
        print("Shredding is best-effort: copy-on-write, journaling, snapshots, and");
        print("SSD wear-levelling can keep old blocks; the vault is the safe copy.");
    }

    private void printMergeHelp() {
        print("Usage: x-vault merge <manifest> [options]");
        print("");
        print("Options:");
        print("  -p, --password <text>     Password (prompted when omitted)");
        print("      --password-env <name> Read the password from an environment variable");
        print("  -o, --output <path>       Restore here (default: original name beside the manifest)");
        print("      --overwrite           Replace an existing output");
        print("  -q, --quiet               Do not print progress");
        print("  -h, --help                Show this help");
        print("");
        print("Every piece is authenticated before the merge succeeds; a wrong password");
        print("or a modified piece removes the partial output and exits non-zero.");
    }
}
