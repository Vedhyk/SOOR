#!/usr/bin/env python3
"""
Headless PTY driver for Antigravity CLI (`agy`) dictation.

Replaces macOS-only `SoorDraft.app` so `scripts/soor-agy-mic-bridge.mjs` can
keep a single warm `agy` session running on Linux (e.g. Oracle Cloud Free ARM)
or macOS using only Python 3's standard library.

Protocol (identical to `SoorDraft --widget`):
  stdin  commands: start | stop | cancel
  stdout events:   ready | signin | recording | live:<json> | <json-final>
"""
from __future__ import annotations

import argparse
import errno
import fcntl
import json
import os
import pty
import re
import select
import shutil
import signal
import struct
import sys
import tempfile
import termios
import time

ESC_F5 = b"\x1b[15~"
CTRL_G = b"\x07"
LOOPBACK_RE = re.compile(r"^127\.0\.0\.1:[0-9]{2,5}$")

# Matches ANSI CSI, OSC, and simple escape sequences.
ANSI_RE = re.compile(
    r"\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)"  # OSC
    r"|\x1b\[[0-?]*[ -/]*[@-~]"           # CSI
    r"|\x1b[@-Z\\-_]"                     # 2-char ESC
)
CLEAR_SCREEN_RE = re.compile(r"\x1b\[(?:2J|3J|H)")

SIGNIN_MARKERS = (
    "sign in with google",
    "continue with google",
    "use enterprise sso",
    "log in with google",
    "login with google",
    "please sign in",
    "please log in",
    "agy login",
)

CHROME_SUBSTRINGS = (
    "? for shortcuts",
    "esc to discard",
    "enter or f5",
    "Recording",
)

MOCK_FIXTURE = r"""
stty raw -echo
for turn in 1 2; do
  if [[ "$turn" == "1" ]]; then
    printf '\033[2J\033[H> \r\n? for shortcuts\r\n'
  else
    printf '\033[2J\033[H> \r\nAuto mode (shift+tab to cycle)\r\n'
  fi
  IFS= read -r -n 5 keys
  [[ "$keys" == $'\033[15~' ]] || exit 21
  printf '\033[2J\033[HRecording 0:01 enter or f5 to insert · esc to discard\r\n> សួស្តី SOOR\r\n'
  IFS= read -r -n 5 keys
  [[ "$keys" == $'\033[15~' ]] || exit 22
  if [[ "$turn" == "1" ]]; then
    printf '\033[2J\033[H> សួស្តី SOOR\r\n? for shortcuts\r\n'
  else
    printf '\r\nFinishing up... esc to discard\r\n\033[J\033M? for shortcuts\r'
  fi
  IFS= read -r -n 1 key
  [[ "$key" == $'\007' ]] || exit 23
  if [[ "$turn" == "1" ]]; then
    printf 'ខ្មែរ SOOR ស្ត្រី' > draft
  else
    printf 'Hello SOOR ២' > draft
  fi
  "$EDITOR" draft || exit 24
  [[ ! -s draft ]] || exit 25
  unlink draft
done
sleep 1
"""


def emit(line: str) -> None:
    sys.stdout.write(line + "\n")
    sys.stdout.flush()


def is_chrome_line(line: str) -> bool:
    if not line:
        return True
    if any(marker in line for marker in CHROME_SUBSTRINGS):
        return True
    return line.startswith("───") or line.startswith("━━━")


def extract_live_draft(lines: list[str]) -> str | None:
    idx = None
    for i in range(len(lines) - 1, -1, -1):
        if re.match(r"^>\s", lines[i]):
            idx = i
            break
    if idx is None or "shift+tab to cycle" in lines[idx].lower():
        return None
    parts: list[str] = []
    for offset, raw in enumerate(lines[idx:]):
        if offset > 0 and is_chrome_line(raw):
            break
        body = re.sub(r"^>\s+", "", raw) if offset == 0 else raw
        trimmed = body.strip()
        if trimmed:
            parts.append(trimmed)
    draft = " ".join(parts)
    return draft if draft else None


def normalize_screen(raw: str) -> list[str]:
    """Maintain a clean list of non-empty visible lines from ANSI terminal text."""
    cleaned = ANSI_RE.sub("", raw).replace("\r\n", "\n")
    out: list[str] = []
    for chunk in cleaned.split("\n"):
        # Respect carriage-return overwrites on the same line.
        if "\r" in chunk:
            chunk = chunk.split("\r")[-1]
        trimmed = chunk.strip()
        if trimmed:
            out.append(trimmed)
    return out[-40:]


def find_agy_binary(explicit: str | None) -> str | None:
    if explicit:
        return explicit if os.path.isfile(explicit) and os.access(explicit, os.X_OK) else None
    found = shutil.which("agy")
    if found:
        return found
    home = os.path.expanduser("~")
    for candidate in (
        os.path.join(home, ".local", "bin", "agy"),
        "/opt/homebrew/bin/agy",
        "/usr/local/bin/agy",
        "/usr/bin/agy",
    ):
        if os.path.isfile(candidate) and os.access(candidate, os.X_OK):
            return candidate
    return None


def set_winsize(fd: int, rows: int = 30, cols: int = 100) -> None:
    try:
        fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))
    except OSError:
        pass


def main() -> int:
    parser = argparse.ArgumentParser(description="Headless PTY driver for agy CLI dictation")
    parser.add_argument("--agy-bin", default=None, help="Path to agy executable")
    parser.add_argument("--editor", default=None, help="Path to soor-agy-editor.sh")
    parser.add_argument("--cwd", default=None, help="Working directory for agy")
    parser.add_argument("--single-shot", action="store_true", help="Exit after one final draft")
    parser.add_argument("--mock", action="store_true", help="Run built-in mock fixture")
    parser.add_argument("--rows", type=int, default=30)
    parser.add_argument("--cols", type=int, default=100)
    args = parser.parse_args()

    script_dir = os.path.dirname(os.path.abspath(__file__))
    editor_path = args.editor or os.path.join(script_dir, "soor-agy-editor.sh")
    if not os.path.isfile(editor_path) or not os.access(editor_path, os.X_OK):
        sys.stderr.write(f"Editor hook not executable: {editor_path}\n")
        return 2

    if args.mock:
        executable = "/bin/bash"
        cmd = [executable, "-c", MOCK_FIXTURE]
    else:
        agy_bin = find_agy_binary(args.agy_bin)
        if not agy_bin:
            sys.stderr.write("agy binary not found; install agy or pass --agy-bin\n")
            emit("signin")
            return 3

    workdir = tempfile.mkdtemp(prefix="soor-agy-pty-")
    os.chmod(workdir, 0o700)
    # The CLI parses its editor as a command. Keep checkout spaces out of it.
    editor_link = os.path.join(workdir, "soor-editor")
    os.symlink(os.path.abspath(editor_path), editor_link)
    editor_path = editor_link
    if not args.mock:
        cmd = [agy_bin, "--settings", json.dumps({"editor": editor_path})]
    fifo_path = os.path.join(workdir, "result")
    os.mkfifo(fifo_path, 0o600)
    fifo_fd = os.open(fifo_path, os.O_RDWR | os.O_NONBLOCK)

    child_cwd = args.cwd or workdir
    os.makedirs(child_cwd, exist_ok=True)

    env = os.environ.copy()
    mic = env.get("ANTIGRAVITY_MIC", "")
    if mic and not LOOPBACK_RE.match(mic):
        env.pop("ANTIGRAVITY_MIC", None)
    env["TERM"] = "xterm-256color"
    env["LANG"] = env.get("LANG", "en_US.UTF-8")
    env["EDITOR"] = editor_path
    env["SOOR_DRAFT_PIPE"] = fifo_path

    master_fd, slave_fd = pty.openpty()
    set_winsize(slave_fd, args.rows, args.cols)

    pid = os.fork()
    if pid == 0:
        os.close(master_fd)
        os.close(fifo_fd)
        os.setsid()
        fcntl.ioctl(slave_fd, termios.TIOCSCTTY, 0)
        os.dup2(slave_fd, 0)
        os.dup2(slave_fd, 1)
        os.dup2(slave_fd, 2)
        if slave_fd > 2:
            os.close(slave_fd)
        os.chdir(child_cwd)
        try:
            os.execvpe(cmd[0], cmd, env)
        except OSError as err:
            os.write(2, f"exec failed: {err}\n".encode("utf-8", errors="replace"))
            os._exit(127)

    os.close(slave_fd)
    fcntl.fcntl(master_fd, fcntl.F_SETFL, os.O_NONBLOCK)
    stdin_fd = sys.stdin.fileno()
    fcntl.fcntl(stdin_fd, fcntl.F_SETFL, os.O_NONBLOCK)

    phase = "loading"
    deadline = time.monotonic() + 45.0
    screen_buf = ""
    fifo_buf = bytearray()
    stdin_buf = b""
    last_live = ""
    prev_prompt = ""
    stable_since: float | None = None
    finish_ready = False
    running = True
    exit_code = 0

    def terminate_child() -> None:
        nonlocal running
        running = False
        try:
            os.kill(pid, signal.SIGTERM)
        except OSError:
            pass

    def handle_sig(_signum: int, _frame: object) -> None:
        terminate_child()

    signal.signal(signal.SIGTERM, handle_sig)
    signal.signal(signal.SIGINT, handle_sig)

    def write_pty(data: bytes) -> None:
        try:
            os.write(master_fd, data)
        except OSError:
            pass

    def handle_command(line: str) -> None:
        nonlocal screen_buf
        nonlocal phase, deadline, last_live, prev_prompt, stable_since, finish_ready, exit_code
        if line == "start" and phase == "ready":
            phase = "starting"
            deadline = time.monotonic() + 6.0
            last_live = ""
            prev_prompt = ""
            stable_since = None
            finish_ready = False
            write_pty(ESC_F5)
        elif line == "stop" and phase == "recording":
            # Incremental repaints can leave the previous recording footer in history.
            screen_buf = ""
            phase = "finishing"
            deadline = time.monotonic() + 15.0
            prev_prompt = ""
            stable_since = None
            finish_ready = False
            write_pty(ESC_F5)
        elif line == "cancel":
            exit_code = 0
            terminate_child()
        elif line in ("start", "stop"):
            # Ignore stale transitions cleanly so a warm session doesn't crash on race conditions.
            pass

    try:
        while running:
            now = time.monotonic()
            if now > deadline:
                sys.stderr.write(f"Timed out in phase={phase}\n")
                exit_code = 4
                break

            read_fds = [master_fd, stdin_fd, fifo_fd]
            try:
                ready, _, _ = select.select(read_fds, [], [], 0.03)
            except InterruptedError:
                continue

            if stdin_fd in ready:
                try:
                    chunk = os.read(stdin_fd, 4096)
                except BlockingIOError:
                    chunk = b""
                if chunk == b"":
                    break
                stdin_buf += chunk
                while b"\n" in stdin_buf:
                    raw_line, stdin_buf = stdin_buf.split(b"\n", 1)
                    handle_command(raw_line.decode("utf-8", errors="ignore").strip())

            if master_fd in ready:
                try:
                    chunk = os.read(master_fd, 8192)
                except BlockingIOError:
                    chunk = b""
                except OSError as err:
                    if err.errno == errno.EIO:
                        break
                    raise
                if chunk == b"":
                    break
                text = chunk.decode("utf-8", errors="replace")
                # Reset buffer on full screen clear so stale frames don't linger.
                if CLEAR_SCREEN_RE.search(text):
                    parts = CLEAR_SCREEN_RE.split(text)
                    screen_buf = parts[-1]
                else:
                    screen_buf = (screen_buf + text)[-16384:]
                # CLI 1.6 erases the "Finishing up... esc to discard" line with ESC[1K
                # and redraws the right-hand mode/model status ("auto · <model>").
                if phase == "finishing" and "\x1b[1K" in text and " · " in ANSI_RE.sub("", text):
                    finish_ready = True

            if fifo_fd in ready:
                try:
                    chunk = os.read(fifo_fd, 4096)
                except BlockingIOError:
                    chunk = b""
                if chunk:
                    fifo_buf.extend(chunk)
                    if len(fifo_buf) > 131_072:
                        sys.stderr.write("Draft payload exceeded 128 KiB cap\n")
                        exit_code = 5
                        break
                    if 0 in fifo_buf:
                        nul = fifo_buf.index(0)
                        raw_text = bytes(fifo_buf[:nul]).decode("utf-8", errors="replace")
                        del fifo_buf[: nul + 1]
                        emit(json.dumps(raw_text, ensure_ascii=False))
                        if args.single_shot:
                            exit_code = 0
                            break
                        phase = "loading"
                        deadline = time.monotonic() + 10.0
                        last_live = ""
                        prev_prompt = ""
                        stable_since = None

            if phase in ("ready", "reading"):
                continue

            lines = normalize_screen(screen_buf)
            if not lines and phase != "finishing":
                continue
            recording = any("Recording" in ln for ln in lines) and any("esc to discard" in ln for ln in lines)

            if phase == "loading":
                screen_low = " ".join(lines).lower()
                if "trust" in screen_low and "?" in screen_low:
                    write_pty(b"\r")
                    screen_buf = ""
                    continue
                if any(marker in screen_low for marker in SIGNIN_MARKERS):
                    emit("signin")
                    exit_code = 3
                    break
                has_prompt = any(ln == ">" or re.match(r"^>\s", ln) for ln in lines)
                # CLI 1.6 replaces the shortcuts footer with an agent mode hint.
                has_footer = any("? for shortcuts" in ln or "shift+tab to cycle" in ln.lower() for ln in lines)
                restored = ">" in lines and any("esc to dismiss" in ln.lower() for ln in lines)
                if has_prompt and (has_footer or restored):
                    if any("esc to dismiss" in ln.lower() for ln in lines):
                        write_pty(b"\x1b")
                    screen_buf = ""
                    phase = "ready"
                    deadline = float("inf")
                    emit("ready")

            elif phase == "starting":
                if recording:
                    phase = "recording"
                    deadline = float("inf")
                    emit("recording")

            elif phase == "recording":
                live = extract_live_draft(lines)
                if live and live != last_live:
                    last_live = live
                    emit("live:" + json.dumps(live, ensure_ascii=False))

            elif phase == "finishing":
                live = extract_live_draft(lines)
                if live and live != last_live:
                    last_live = live
                    emit("live:" + json.dumps(live, ensure_ascii=False))
                # CLI 1.6 redraws only the footer when transcription ends.
                # Read the real draft via the editor, never from the terminal history.
                footer = max(screen_buf.rfind("? for shortcuts"),
                             screen_buf.lower().rfind("shift+tab to cycle"))
                if not finish_ready and footer <= screen_buf.rfind("esc to discard") and now < deadline - 3:
                    stable_since = None
                else:
                    # A partial repaint may omit the footer. After 12 seconds
                    # try the same editor shortcut once, never Enter or Send.
                    prompt = screen_buf[max(0, footer):]
                    if prompt != prev_prompt or stable_since is None:
                        prev_prompt = prompt
                        stable_since = time.monotonic()
                    elif time.monotonic() - stable_since >= 0.15:
                        phase = "reading"
                        deadline = time.monotonic() + 5.0
                        write_pty(CTRL_G)
    finally:
        terminate_child()
        try:
            os.close(master_fd)
        except OSError:
            pass
        try:
            os.close(fifo_fd)
        except OSError:
            pass
        reap_deadline = time.monotonic() + 1.5
        while True:
            try:
                waited_pid, _ = os.waitpid(pid, os.WNOHANG)
            except ChildProcessError:
                break
            except OSError:
                break
            if waited_pid == pid:
                break
            if time.monotonic() >= reap_deadline:
                try:
                    os.kill(pid, signal.SIGKILL)
                except OSError:
                    pass
                try:
                    os.waitpid(pid, 0)
                except OSError:
                    pass
                break
            time.sleep(0.05)
        shutil.rmtree(workdir, ignore_errors=True)

    return exit_code


if __name__ == "__main__":
    raise SystemExit(main())
