"""One clean call to the coding agent: one question in, one text out, on the subscription.

The model gets our two texts and no tools, MCP servers, settings, hooks, memory or CLAUDE.md. The program adds two things that no flag turns
off: the e-mail address of the account, and a few lines about the computer (folder, system, date). CLAUDE_CODE_SIMPLE=1 would, but then the
subscription's login is refused. So neither may get into what we publish: the folder's path is a neutral one, and an answer with anything
personal in it is not stored. `python ask.py` shows what the program would send, without making a call.
"""
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import personal

MODEL, EFFORT, SECONDS = "claude-opus-5-6", "max", 1800
SYSTEM = (Path(__file__).parent / "prompts/system.md").read_text(encoding="utf-8")
# What we keep of the program's own report. The rest names the session, or says when the login ends.
KEPT = ("subtype", "is_error", "stop_reason", "num_turns", "duration_ms", "duration_api_ms", "total_cost_usd", "usage", "modelUsage",
        "permission_denials")


class NoAnswer(Exception):
    """The call itself failed: a limit, the network, the login. It says nothing about a wish and is no try."""


class NoRequest(Exception):
    """The program ended without sending us one whole request, so nobody knows what it would send."""


class Personal(Exception):
    """The answer holds personal data. It is not stored, and a person decides what to do."""


def empty_folder():
    """A new empty folder outside every repository and outside the owner's own folders, because the model sees its path."""
    place = Path(__file__).resolve().parents[3]
    if personal.kinds(str(place)):
        raise Personal("the path of the working folder")
    return tempfile.TemporaryDirectory(prefix=".empty-", dir=place)


def command(system):
    return [shutil.which("claude") or "claude", "-p", "--model", MODEL, "--effort", EFFORT, "--system-prompt", system, "--tools", "",
            "--strict-mcp-config", "--mcp-config", '{"mcpServers":{}}', "--setting-sources", "", "--safe-mode",
            "--disable-slash-commands", "--no-chrome", "--no-session-persistence", "--output-format", "json"]


def environment():
    """This one, without anything meant for the agent. An API key would be used before the subscription, so it goes too."""
    ours = {k: v for k, v in os.environ.items() if not k.upper().startswith(("CLAUDE", "ANTHROPIC", "OTEL", "MCP", "ENABLE_CLAUDE"))}
    return ours | {"CLAUDE_CODE_DISABLE_AUTO_MEMORY": "1", "CLAUDE_CODE_DISABLE_CLAUDE_MDS": "1", "ENABLE_CLAUDEAI_MCP_SERVERS": "false",
                   "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1"}


def ask(question, folder, system=SYSTEM):
    """Stores question.txt, answer.txt and call.json in `folder` and returns (answer, call). A stored answer is used again."""
    folder = Path(folder)
    digest = hashlib.sha256(json.dumps([MODEL, EFFORT, system, question]).encode()).hexdigest()
    if (folder / "call.json").exists():
        call = json.loads((folder / "call.json").read_text(encoding="utf-8"))
        if call["asked"] != digest:
            raise ValueError(f"{folder} holds the answer to another question")
        return (folder / "answer.txt").read_text(encoding="utf-8"), call
    with empty_folder() as empty:
        try:
            done = subprocess.run(command(system), input=question, capture_output=True, text=True, encoding="utf-8",
                                  cwd=empty, env=environment(), timeout=SECONDS)
        except subprocess.TimeoutExpired as late:
            raise NoAnswer(f"no answer within {SECONDS} s") from late
    try:
        report = json.loads(done.stdout)
    except ValueError as error:
        raise NoAnswer(f"exit {done.returncode}, no report") from error
    if report.get("is_error") or not isinstance(report.get("result"), str):
        raise NoAnswer(f"{report.get('subtype')}, status {report.get('api_error_status')}")  # its text may name the account
    if set(report["modelUsage"]) != {MODEL}:
        raise NoAnswer(f"answered by {sorted(report['modelUsage'])}")
    if found := personal.kinds(report["result"]):
        raise Personal(f"the answer: {', '.join(found)}")
    call = {"asked": digest, "model": MODEL, "effort": EFFORT, "cut_off": report["stop_reason"] != "end_turn"} | {k: report.get(k) for k in KEPT}
    folder.mkdir(parents=True, exist_ok=True)
    # Without newline="" Windows would store other line ends than the model wrote.
    for name, text in (("question.txt", question), ("answer.txt", report["result"]), ("call.json", json.dumps(call, indent=1) + "\n")):
        with open(folder / name, "w", encoding="utf-8", newline="") as file:
            file.write(text)
    return report["result"], call


class Listener(BaseHTTPRequestHandler):
    """Takes the place of the model's address. It keeps each whole request for an answer, without its headers: they hold the login."""

    def do_POST(self):
        length = int(self.headers.get("Content-Length") or 0)
        body = self.rfile.read(length)
        if len(body) < length:
            return  # the program ended in the middle of it, so nobody waits for an answer
        if self.path.split("?")[0] == "/v1/messages" and body:
            self.server.bodies.append(body)
        answer = b'{"type":"error","error":{"type":"api_error","message":"nobody answers here"}}'
        self.send_response(500)  # after a 400 the program sends other forms of its request, after this one nothing more
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(answer)))
        self.end_headers()
        self.wfile.write(answer)

    def log_message(self, *_):
        pass


def request(question, system=SYSTEM):
    """The request the program would send: the first one. Another one would only be about our refusal. It goes to a port of our own,
    so no model gets it.

    We don't take it from the file that the program can write of it (OTEL_LOG_RAW_API_BODIES): it can end before that file is whole."""
    with empty_folder() as empty, ThreadingHTTPServer(("127.0.0.1", 0), Listener) as server:
        server.bodies = []
        threading.Thread(target=server.serve_forever, daemon=True).start()
        nowhere = {"ANTHROPIC_BASE_URL": f"http://127.0.0.1:{server.server_port}", "CLAUDE_CODE_MAX_RETRIES": "0"}
        try:
            done = subprocess.run(command(system), input=question, capture_output=True, text=True, encoding="utf-8", cwd=empty,
                                  env=environment() | nowhere, timeout=60)
        except subprocess.TimeoutExpired as late:
            raise NoRequest("the program did not end within 60 s") from late
        finally:
            server.shutdown()
    if not server.bodies:
        # Hidden before it is cut: half an address or key is not known as one any more.
        said = personal.hidden(done.stderr.strip() or done.stdout.strip())[-500:]
        raise NoRequest(f"exit {done.returncode}, and not one whole request. The program said: {said or 'nothing'}")
    return json.loads(server.bodies[0])


def seen(body):
    """Every text the model gets from this request, in order."""
    parts = [body["system"]] + [message["content"] for message in body["messages"]]
    return [text for part in parts for text in ([part] if isinstance(part, str) else [block.get("text", json.dumps(block)) for block in part])]


if __name__ == "__main__":
    body = request("OUR QUESTION")
    json.dump({"model": body["model"], "tools": body["tools"], "output_config": body["output_config"], "seen": [personal.hidden(text) for text in seen(body)]}, sys.stdout, indent=1)
