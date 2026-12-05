// Deterministic recursive scan of a folder into vault entries.
//
// Directory names are recorded too, so an empty folder survives the
// round-trip instead of disappearing.

import System.io.FileSystem
import types.{VaultEntry, VaultScan, VaultPaths}

export class FolderScanner {
    public static VaultScan scan(string root) {
        if (!FileSystem.exists(root)) {
            throw new FileSystemException("Input folder does not exist: " + root);
        }
        if (!FileSystem.isDirectory(root)) {
            throw new FileSystemException("Input path is not a folder: " + root);
        }

        let VaultEntry[] files = [];
        let string[] directories = [];
        FolderScanner.walk(root, "", files, directories);
        return new VaultScan(files, directories);
    }

    private static void walk(
        string root,
        string relative,
        VaultEntry[] files,
        string[] directories
    ) {
        let string directory = relative.length === 0
            ? root
            : VaultPaths.join(root, relative);

        for (let string name of FileSystem.listDirectory(directory)) {
            let string childRelative = relative.length === 0
                ? name
                : relative + "/" + name;
            let string childPath = VaultPaths.join(root, childRelative);

            if (FileSystem.isDirectory(childPath)) {
                VaultPaths.validateRelative(childRelative, "Folder entry");
                directories.push(childRelative);
                FolderScanner.walk(root, childRelative, files, directories);
                continue;
            }
            if (FileSystem.isFile(childPath)) {
                VaultPaths.validateRelative(childRelative, "Folder entry");
                files.push(new VaultEntry(childRelative, FileSystem.size(childPath)));
                continue;
            }
            throw new FileSystemException(
                "Unsupported filesystem entry: " + childPath
            );
        }
    }
}
