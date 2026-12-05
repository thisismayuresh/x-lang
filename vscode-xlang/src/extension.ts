import * as vscode from 'vscode';
import * as path from 'path';
import * as fs from 'fs';
import { LanguageClient, LanguageClientOptions, ServerOptions, TransportKind } from 'vscode-languageclient/node';

let client: LanguageClient | undefined;
let outputChannel: vscode.LogOutputChannel | undefined;

function log(message: string): void {
    outputChannel?.appendLine(message);
    console.log(`[xlang] ${message}`);
}

function isFile(candidate: string): boolean {
    try {
        return fs.statSync(candidate).isFile();
    } catch {
        return false;
    }
}

/**
 * Resolve the `xlsp` server binary. Order:
 *   1. `xlang.serverPath` setting
 *   2. bundled `server/xlsp` inside the installed extension (the packaged
 *      copy, so a fresh install works without a toolchain)
 *   3. workspace `target/{release,debug}/xlsp` (building this repo)
 *   4. workspace `vscode-xlang/server/xlsp`
 *   5. extension parent `target/{release,debug}/xlsp` (F5 development host)
 *   6. `xlsp` on PATH
 */
function resolveServerBinary(context: vscode.ExtensionContext): string {
    const configured = (vscode.workspace.getConfiguration('xlang').get<string>('serverPath') ?? '').trim();
    if (configured) {
        return configured;
    }

    const exe = process.platform === 'win32' ? 'xlsp.exe' : 'xlsp';
    const candidates: string[] = [context.asAbsolutePath(path.join('server', exe))];
    for (const folder of vscode.workspace.workspaceFolders ?? []) {
        const root = folder.uri.fsPath;
        candidates.push(path.join(root, 'target', 'release', exe));
        candidates.push(path.join(root, 'target', 'debug', exe));
        candidates.push(path.join(root, 'vscode-xlang', 'server', exe));
    }
    // F5 launches the extension from `<repo>/vscode-xlang`, so the built
    // binaries sit one directory up.
    const repoRoot = path.dirname(context.extensionPath);
    candidates.push(path.join(repoRoot, 'target', 'release', exe));
    candidates.push(path.join(repoRoot, 'target', 'debug', exe));

    for (const candidate of candidates) {
        if (isFile(candidate)) {
            return candidate;
        }
    }
    return exe; // PATH lookup — spawn fails with a clear error if missing
}

type Settings = { enableTypeChecking: boolean | null; strictTyping: boolean | null };

/**
 * Only explicitly configured values are sent. `null` clears an override in the
 * server so it falls back to the project's `x.toml` (whose type-check flags
 * are the same ones `x check` uses).
 */
function readSettings(): Settings {
    const config = vscode.workspace.getConfiguration('xlang');
    return {
        enableTypeChecking: explicitBoolean(config, 'enableTypeChecking'),
        strictTyping: explicitBoolean(config, 'strictTyping')
    };
}

function explicitBoolean(
    config: vscode.WorkspaceConfiguration,
    key: string
): boolean | null {
    const inspected = config.inspect<boolean>(key);
    if (!inspected) {
        return null;
    }
    const candidates = [
        inspected.workspaceFolderLanguageValue,
        inspected.workspaceLanguageValue,
        inspected.globalLanguageValue,
        inspected.workspaceFolderValue,
        inspected.workspaceValue,
        inspected.globalValue
    ];
    for (const value of candidates) {
        if (typeof value === 'boolean') {
            return value;
        }
    }
    return null;
}

function startClient(context: vscode.ExtensionContext): void {
    const serverBinary = resolveServerBinary(context);
    log(`Using server: ${serverBinary}`);

    const serverOptions: ServerOptions = {
        run: {
            command: serverBinary,
            args: [],
            transport: TransportKind.stdio
        },
        debug: {
            command: serverBinary,
            args: [],
            transport: TransportKind.stdio
        }
    };

    const clientOptions: LanguageClientOptions = {
        documentSelector: [{ scheme: 'file', language: 'x' }],
        synchronize: {
            fileEvents: vscode.workspace.createFileSystemWatcher('**/*.{x,toml}')
        },
        initializationOptions: readSettings(),
        outputChannel
    };

    client = new LanguageClient(
        'xlang',
        'X Language Server',
        serverOptions,
        clientOptions
    );

    client.start().then(
        () => log('X Language Server started'),
        (error: unknown) => {
            const message = error instanceof Error ? error.message : String(error);
            log(`X Language Server failed to start: ${message}`);
            vscode.window.showErrorMessage(
                `X Language Server failed to start (${serverBinary}). ` +
                'Build it with "cargo build --release --bin xlsp", set "xlang.serverPath", ' +
                'or see the "X Language" output channel for details.'
            );
        }
    );
}

export function activate(context: vscode.ExtensionContext) {
    outputChannel = vscode.window.createOutputChannel('X Language', { log: true });
    log('X Language extension activated');

    startClient(context);

    context.subscriptions.push(
        vscode.commands.registerCommand('xlang.restartServer', async () => {
            try {
                if (client) {
                    await client.stop();
                    client = undefined;
                }
                // Re-resolve the binary so a changed `xlang.serverPath`
                // is picked up, not just the old process restarted.
                startClient(context);
                vscode.window.showInformationMessage('X Language Server restarted');
            } catch (error) {
                const message = error instanceof Error ? error.message : String(error);
                log(`Restart failed: ${message}`);
                vscode.window.showErrorMessage('X Language Server restart failed');
            }
        })
    );

    context.subscriptions.push(
        vscode.commands.registerCommand('xlang.checkFile', async () => {
            const editor = vscode.window.activeTextEditor;
            if (editor && editor.document.languageId === 'x') {
                await client?.sendNotification('textDocument/didSave', {
                    textDocument: { uri: editor.document.uri.toString() }
                });
                vscode.window.showInformationMessage('Type check triggered');
            }
        })
    );

    context.subscriptions.push(
        vscode.workspace.onDidChangeConfiguration(e => {
            if (e.affectsConfiguration('xlang')) {
                if (e.affectsConfiguration('xlang.serverPath')) {
                    void vscode.window.showInformationMessage(
                        'Restart the X Language Server to apply the new path.'
                    );
                    return;
                }
                void client?.sendNotification('workspace/didChangeConfiguration', {
                    settings: readSettings()
                });
            }
        })
    );

    context.subscriptions.push(outputChannel);
}

export function deactivate(): Thenable<void> | undefined {
    if (!client) {
        return undefined;
    }
    return client.stop();
}
