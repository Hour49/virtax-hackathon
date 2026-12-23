"""Throwaway stand-in for `control`: answers the doorman on the server's own
127.0.0.1 and writes down who the doorman says is calling.

    control.py PORT LOG
"""
import json, sys, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlsplit

LOG = open(sys.argv[2], "a", buffering=1)
PEOPLE = ["Ana", "Marcel", "Chloe", "Dan", "Eve", "Farid"]
DATA = {
    "/v1/me": {"name": "Ana", "role": "teacher", "now": "2026-12-14T09:00:00Z"},
    "/v1/assignments": [
        {"id": n, "title": f"Assignment {n}", "due": f"2026-12-{n % 28 + 1:02}T12:00:00Z",
         "text": "Read the chapter. Answer the questions. Bring your notes. " * 4,
         "missing": PEOPLE[n % 5:]} for n in range(1, 41)],
    "/v1/messages": [
        {"id": n, "from": PEOPLE[n % 6], "to": PEOPLE[(n + 1) % 6], "text": f"Message {n}: <b>hello</b>"}
        for n in range(1, 61)],
}


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        at, url = time.time(), urlsplit(self.path)
        if url.path == "/whoami":
            says = {k: v[0] for k, v in parse_qs(url.query).items()}
            answer = {"at": at, "vm": self.headers.get("x-vm-id"), "address": self.headers.get("x-vm-address"),
                      "says": says, "peer": self.client_address[0],
                      "other_x_headers": [k for k in self.headers if k.lower().startswith("x-")
                                          and k.lower() not in ("x-vm-id", "x-vm-address")]}
            LOG.write(json.dumps(answer) + "\n")
        else:
            answer = DATA.get(url.path)
        body = json.dumps(answer).encode()
        self.send_response(200 if answer is not None else 404)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass


ThreadingHTTPServer.request_queue_size = 256
ThreadingHTTPServer(("0.0.0.0" if len(sys.argv) > 3 else "127.0.0.1", int(sys.argv[1])), Handler).serve_forever()
