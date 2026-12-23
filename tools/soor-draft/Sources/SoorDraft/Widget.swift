import AppKit
import SwiftTerm

// A single, unsubmitted CLI draft per widget. SOOR owns the visible controls.
// No terminal contents are copied to the clipboard or treated as a result.
final class Widget {
    static let mock = CommandLine.arguments.contains("--check-widget")
    static let checkPrompt = CommandLine.arguments.contains("--check-prompt")
    static let enabled = mock || checkPrompt || CommandLine.arguments.contains("--widget")
    unowned let app: Draft
    init(_ app: Draft) { self.app = app }

    enum Phase { case loading, ready, starting, recording, finishing, reading }
    private var phase = Phase.loading
    private var deadline = Date().addingTimeInterval(18)
    private let output = FileHandle(fileDescriptor: dup(STDOUT_FILENO), closeOnDealloc: true)
    private var fifo: Int32 = -1
    private var buffer = Data()
    private var stableSince: Date?
    private var previous = ""
    private var lastLive = ""
    private var timer: Timer?

    func prepare(_ folder: String, _ env: inout [String: String]) -> Bool {
        guard fcntl(output.fileDescriptor, F_SETFD, FD_CLOEXEC) >= 0,
              dup2(STDERR_FILENO, STDOUT_FILENO) >= 0 else { return false }
        let path = folder + "/result"
        guard mkfifo(path, 0o600) == 0 else { return false }
        fifo = Darwin.open(path, O_RDWR | O_NONBLOCK | O_CLOEXEC)
        guard fifo >= 0 else { return false }
        env["SOOR_DRAFT_PIPE"] = path
        DispatchQueue.global().async {
            while let command = readLine() {
                DispatchQueue.main.async { self.receive(command) }
            }
            DispatchQueue.main.async { NSApp.terminate(nil) }
        }
        timer = Timer.scheduledTimer(withTimeInterval: 0.02, repeats: true) { _ in self.tick() }
        return true
    }

    func close() {
        timer?.invalidate()
        if fifo >= 0 { Darwin.close(fifo) }
        if let path = app.work { unlink(path + "/result") }
    }

    private func receive(_ command: String) {
        switch (phase, command) {
        case (.ready, "fixture") where Self.checkPrompt:
            // Manual smoke test with the installed CLI, no microphone or Enter.
            phase = .finishing
            deadline = Date().addingTimeInterval(4)
            app.terminal.send(txt: "ខ្មែរSOORស្ត្រី")
        case (.ready, "start") where !Self.checkPrompt:
            phase = .starting
            deadline = Date().addingTimeInterval(4)
            app.toggle()
        case (.recording, "stop"):
            phase = .finishing
            deadline = Date().addingTimeInterval(15.0)
            app.toggle()
        default:
            // Includes a release before Google connected. Never start it late.
            NSApp.terminate(nil)
        }
    }

    private func send(_ value: String) {
        output.write(Data((value + "\n").utf8))
    }

    private func isChromeLine(_ line: String) -> Bool {
        line.isEmpty
            || line.contains("? for shortcuts")
            || line.contains("esc to discard")
            || line.contains("enter or f5")
            || line.contains("Recording")
            || line.hasPrefix("───")
            || line.hasPrefix("━━━")
    }

    private struct TermRow {
        let text: String
        let isWrapped: Bool
    }

    private func emitLiveIfChanged(_ rows: [TermRow]) {
        guard !Self.mock,
              let index = rows.lastIndex(where: { $0.text.hasPrefix("> ") }) else {
            return
        }
        var draft = ""
        for (offset, row) in rows[index...].enumerated() {
            if offset > 0 && !row.isWrapped && isChromeLine(row.text) { break }
            let body = offset == 0 ? String(row.text.dropFirst(2)) : row.text
            let trimmed = body.trimmingCharacters(in: .whitespaces)
            if trimmed.isEmpty { continue }
            if draft.isEmpty {
                draft = trimmed
            } else if row.isWrapped {
                // Soft-wrapped terminal rows continue the previous line without a word break.
                draft += trimmed
            } else {
                draft += " " + trimmed
            }
        }
        guard !draft.isEmpty, draft != lastLive,
              let json = try? JSONEncoder().encode(draft) else {
            return
        }
        lastLive = draft
        send("live:" + String(decoding: json, as: UTF8.self))
    }

    private func tick() {
        if Date() > deadline { return NSApp.terminate(nil) }
        if phase == .reading {
            var bytes = [UInt8](repeating: 0, count: 4096)
            let count = Darwin.read(fifo, &bytes, bytes.count)
            guard count > 0 else { return }
            buffer.append(contentsOf: bytes.prefix(count))
            if buffer.count > 65536 { return NSApp.terminate(nil) }
            if buffer.last == 0 {
                if let text = String(data: buffer.dropLast(), encoding: .utf8),
                   let json = try? JSONEncoder().encode(text) {
                    send(String(decoding: json, as: UTF8.self))
                }
                NSApp.terminate(nil)
            }
            return
        }
        if phase == .ready { return }
        let term = app.terminal.getTerminal()
        let rows = (0..<term.rows).compactMap { row -> TermRow? in
            guard let line = term.getLine(row: row) else { return nil }
            let text = line.translateToString(trimRight: true).trimmingCharacters(in: .whitespaces)
            return TermRow(text: text, isWrapped: line.isWrapped)
        }
        let lines = rows.map(\.text)
        let recording = lines.contains { $0.contains("Recording") } &&
                        lines.contains { $0.contains("esc to discard") }
        switch phase {
        case .loading:
            let screen = lines.joined(separator: " ").lowercased()
            if screen.contains("trust") && screen.contains("?") {
                app.terminal.send(txt: "\r")
                return
            }
            if ["sign in with google", "log in with google", "login with google",
                "please sign in", "please log in", "agy login"].contains(where: screen.contains) {
                send("signin")
                return NSApp.terminate(nil)
            }
            if lines.contains(">") && lines.contains(where: { $0.contains("? for shortcuts") }) {
                phase = .ready
                deadline = .distantFuture
                send("ready")
            }
        case .starting:
            if recording {
                phase = .recording
                deadline = .distantFuture
                send("recording")
            }
        case .recording:
            if !recording { NSApp.terminate(nil) }
            emitLiveIfChanged(rows)
        case .finishing:
            emitLiveIfChanged(rows)
            guard !recording, let index = lines.lastIndex(where: { $0.hasPrefix("> ") }),
                  !lines.contains(where: { $0.contains("esc to discard") }) else {
                stableSince = nil
                return
            }
            let prompt = lines[index...].joined(separator: "\n")
            if previous != prompt || stableSince == nil {
                previous = prompt
                stableSince = Date()
            } else if let since = stableSince, Date().timeIntervalSince(since) >= 0.35 {
                phase = .reading
                app.formatDraft()
            }
        default: break
        }
    }

    static let fixture = #"""
    stty raw -echo
    printf '\033[2J\033[H> \r\n? for shortcuts'
    IFS= read -r -n 5 keys
    [[ "$keys" == $'\033[15~' ]] || exit 21
    printf '\033[2J\033[HRecording 0:01 enter or f5 to insert · esc to discard'
    IFS= read -r -n 5 keys
    [[ "$keys" == $'\033[15~' ]] || exit 22
    printf '\033[2J\033[H> example\r\n? for shortcuts'
    IFS= read -r -n 1 key
    [[ "$key" == $'\007' ]] || exit 23
    printf 'ខ្មែរSOORស្ត្រី' > draft
    "$EDITOR" draft || exit 24
    unlink draft
    sleep 2
    """#
}
