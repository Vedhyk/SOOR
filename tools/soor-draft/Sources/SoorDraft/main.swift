import AppKit
import SwiftTerm

// Keep the interactive CLI in front of the user. Only its own voice and
// editor shortcuts are sent. The bridge never submits a prompt.
final class Draft: NSObject, NSApplicationDelegate, LocalProcessTerminalViewDelegate {
    let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 790, height: 510),
                          styleMask: [.titled, .closable, .miniaturizable, .resizable],
                          backing: .buffered, defer: false)
    let terminal = LocalProcessTerminalView(frame: NSRect(x: 0, y: 0, width: 750, height: 375))
    let note = NSTextField(wrappingLabelWithString:
        "ពេលថត សំឡេងនឹងផ្ញើទៅហ្គូហ្គល។ ចាប់ផ្ដើមពីប្រអប់ទទេ ហើយបញ្ឈប់ការថតសិន មុននឹងចម្លង។ ចុច ↵ ដើម្បីផ្ញើសារទៅជំនួយការ។")
    lazy var record = NSButton(title: "ថត ឬបញ្ឈប់   F5", target: self, action: #selector(toggle))
    lazy var copyDraft = NSButton(title: "រៀបចំ និងចម្លង   ⌃G", target: self, action: #selector(formatDraft))
    let test = CommandLine.arguments.contains("--check-bridge")
    var running = false
    lazy var widget = Widget(self)

    func applicationDidFinishLaunching(_ notification: Notification) {
        let menu = NSMenu()
        let appItem = menu.addItem(withTitle: "SOOR Draft", action: nil, keyEquivalent: "")
        appItem.submenu = NSMenu()
        appItem.submenu?.addItem(withTitle: "បិទសេចក្ដីព្រាង", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        NSApp.mainMenu = menu
        window.title = "សូរ   ·   សេចក្ដីព្រាង   —   Antigravity CLI"
        window.isReleasedWhenClosed = false
        window.contentMinSize = NSSize(width: 660, height: 375)
        let local = NSButton(title: "បើក សូរ លើម៉ាស៊ីន", target: self, action: #selector(openLocal))
        let bar = NSStackView(views: [record, copyDraft, local])
        bar.spacing = 12
        note.textColor = .secondaryLabelColor
        let root = window.contentView!
        for view in [bar, note, terminal] as [NSView] {
            root.addSubview(view)
            view.translatesAutoresizingMaskIntoConstraints = false
        }
        NSLayoutConstraint.activate([
            bar.leadingAnchor.constraint(equalTo: root.leadingAnchor, constant: 16),
            bar.topAnchor.constraint(equalTo: root.topAnchor, constant: 12),
            note.leadingAnchor.constraint(equalTo: bar.leadingAnchor),
            note.trailingAnchor.constraint(equalTo: root.trailingAnchor, constant: -16),
            note.topAnchor.constraint(equalTo: bar.bottomAnchor, constant: 8),
            terminal.topAnchor.constraint(equalTo: note.bottomAnchor, constant: 12),
            terminal.leadingAnchor.constraint(equalTo: root.leadingAnchor),
            terminal.trailingAnchor.constraint(equalTo: root.trailingAnchor),
            terminal.bottomAnchor.constraint(equalTo: root.bottomAnchor)
        ])
        root.layoutSubtreeIfNeeded()
        window.center()
        if !test && !Widget.enabled {
            window.makeKeyAndOrderFront(nil)
            NSApp.activate(ignoringOtherApps: true)
        }
        terminal.processDelegate = self
        let home = FileManager.default.homeDirectoryForCurrentUser.path
        let paths = [home + "/.local/bin", "/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"]
        let bin = Bundle.main.bundleURL.appendingPathComponent("Contents/Resources").path
        // Isolate SOOR's CLI home from the user's global Antigravity login,
        // without passing SOOR's service keys or editor overrides through.
        let inherited = ["USER", "LOGNAME", "TMPDIR", "__CF_USER_TEXT_ENCODING"]
        var env = ProcessInfo.processInfo.environment.filter { inherited.contains($0.key) }
        if let isolatedHome = ProcessInfo.processInfo.environment["SOOR_AGY_HOME"], !isolatedHome.isEmpty {
            try? FileManager.default.createDirectory(atPath: isolatedHome, withIntermediateDirectories: true,
                                                     attributes: [.posixPermissions: 0o700])
            env["HOME"] = isolatedHome
        } else if let support = try? FileManager.default.url(for: .applicationSupportDirectory,
                                                             in: .userDomainMask, appropriateFor: nil, create: true) {
            let fallbackHome = support.appendingPathComponent("soor/agy-home").path
            try? FileManager.default.createDirectory(atPath: fallbackHome, withIntermediateDirectories: true,
                                                     attributes: [.posixPermissions: 0o700])
            env["HOME"] = fallbackHome
        } else {
            env["HOME"] = home
        }
        env["PATH"] = ([bin] + paths).joined(separator: ":")
        env["TERM"] = "xterm-256color"
        env["LANG"] = "en_US.UTF-8"
        env["EDITOR"] = "soor-draft-editor"
        let folder = NSTemporaryDirectory() + "soor-draft-" + UUID().uuidString
        do {
            try FileManager.default.createDirectory(atPath: folder, withIntermediateDirectories: false,
                                                     attributes: [.posixPermissions: 0o700])
        } catch { return unavailable() }
        work = folder
        let executable: String
        let args: [String]
        if Widget.enabled && !widget.prepare(folder, &env) { return unavailable() }
        if Widget.mock {
            executable = "/bin/bash"
            args = ["-c", Widget.fixture]
        } else if test {
            // No login, network, microphone, or real clipboard in this test.
            executable = "/bin/bash"
            args = ["-c", """
                stty raw -echo
                printf 'READY'
                IFS= read -r -n 6 keys
                [[ "$keys" == $'\\033[15~\\007' ]] || exit 21
                printf 'ខ្មែរSOORស្ត្រី' > draft
                SOOR_DRAFT_TEST=1 "$EDITOR" draft || exit 22
                [[ "$(cat draft)" == 'ខ្មែរ SOOR ស្ត្រី' ]] || exit 23
                unlink draft
                """]
        } else {
            guard let cli = paths.map({ $0 + "/agy" }).first(where: FileManager.default.isExecutableFile) else {
                return unavailable()
            }
            executable = cli
            args = ["--settings", #"{"editor":"soor-draft-editor"}"#]
        }
        var workspace = folder
        if !test && !Widget.mock {
            do {
                let support = try FileManager.default.url(for: .applicationSupportDirectory,
                    in: .userDomainMask, appropriateFor: nil, create: true)
                workspace = support.appendingPathComponent("SOOR/Antigravity").path
                try FileManager.default.createDirectory(atPath: workspace, withIntermediateDirectories: true,
                                                       attributes: [.posixPermissions: 0o700])
            } catch { return unavailable() }
        }
        running = true
        terminal.startProcess(executable: executable, args: args,
                              environment: env.map { "\($0.key)=\($0.value)" }, currentDirectory: workspace)
        window.makeFirstResponder(terminal)
        if test {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) {
                self.toggle()
                self.formatDraft()
            }
            DispatchQueue.main.asyncAfter(deadline: .now() + 8) { exit(24) }
        }
    }

    var work: String?
    func unavailable() {
        running = false
        if Widget.enabled { NSApp.terminate(nil); return }
        record.isEnabled = false
        copyDraft.isEnabled = false
        note.stringValue = "Antigravity is unavailable. បើក សូរ លើម៉ាស៊ីន and hold Option for Khmer or Option + Command for English."
    }
    @objc func toggle() {
        guard running else { return }
        terminal.send([27, 91, 49, 53, 126])
        window.makeFirstResponder(terminal)
    }
    @objc func formatDraft() {
        guard running else { return }
        terminal.send([7])
        window.makeFirstResponder(terminal)
    }
    @objc func openLocal() {
        let workspace = NSWorkspace.shared
        let parent = Bundle.main.bundleURL.deletingLastPathComponent()
        let sibling = parent.lastPathComponent == "Helpers"
            ? parent.deletingLastPathComponent().deletingLastPathComponent()
            : parent.appendingPathComponent("SOOR.app")
        guard let url = Bundle(url: sibling)?.bundleIdentifier == "com.soor.app"
            ? sibling : workspace.urlForApplication(withBundleIdentifier: "com.soor.app") else {
            note.stringValue = "បើក សូរ រួចចុច ⌥ ឱ្យជាប់ ដើម្បីនិយាយ។"
            return
        }
        workspace.openApplication(at: url, configuration: .init()) { _, error in
            DispatchQueue.main.async {
                self.note.stringValue = error == nil ? "សូមបញ្ឈប់ការថតសិន។ ចុច ⌥ ឱ្យជាប់សម្រាប់ភាសាខ្មែរ ឬ ⌥ + ⌘ សម្រាប់ភាសាអង់គ្លេស។" : "មិនអាចបើក សូរ បានទេ។"
            }
        }
    }
    func sizeChanged(source: LocalProcessTerminalView, newCols: Int, newRows: Int) {}
    func setTerminalTitle(source: LocalProcessTerminalView, title: String) {}
    func hostCurrentDirectoryUpdate(source: TerminalView, directory: String?) {}
    func processTerminated(source: TerminalView, exitCode: Int32?) {
        DispatchQueue.main.async {
            self.unavailable()
            if self.test {
                if let path = self.work { rmdir(path) }
                exit(exitCode ?? 25)
            }
        }
    }
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }
    func applicationWillTerminate(_ notification: Notification) {
        if running { terminal.terminate() }
        if Widget.enabled { widget.close() }
        if let path = work { rmdir(path) }
    }
}

let app = NSApplication.shared
let delegate = Draft()
app.delegate = delegate
app.setActivationPolicy(delegate.test || Widget.enabled ? .prohibited : .regular)
app.run()
