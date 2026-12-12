#!/usr/bin/env python3
"""Creates a local test account with N tasks over several board columns and a notebook page.
Usage: seed.py <email> <password> [count]. Talks to localhost only."""
import json, sys, time, uuid, urllib.request, urllib.error

BASE = "http://127.0.0.1:8080"
token = None

def call(method, path, body=None):
    request = urllib.request.Request(BASE + path, method=method, data=None if body is None else json.dumps(body).encode())
    request.add_header("Content-Type", "application/json")
    if method != "GET":
        request.add_header("Idempotency-Key", str(uuid.uuid4()))
    if token:
        request.add_header("Authorization", f"Bearer {token}")
    try:
        with urllib.request.urlopen(request) as response:
            text = response.read()
            return json.loads(text) if text else None
    except urllib.error.HTTPError as error:
        print(method, path, error.code, error.read().decode()[:300], file=sys.stderr)
        raise

email, password = sys.argv[1:3]
count = int(sys.argv[3]) if len(sys.argv) > 3 else 500
credentials = {"email": email, "password": password, "client": "native"}
try:
    auth = call("POST", "/auth/login", credentials)
except urllib.error.HTTPError:
    # Local test account: accepts the server's current placeholder legal texts (HS5).
    legal = [{"kind": t["kind"], "version": t["version"]} for t in call("GET", "/legal")]
    auth = call("POST", "/auth/register", {**credentials, "username": "spike" + uuid.uuid4().hex[:8], "accepted_legal": legal})
token = auth["token"]
print("user", auth["user"]["id"])
board = call("GET", "/board")
have = sum(len(c["cards"]) for c in board["columns"])
while len(board["columns"]) < 4:
    call("POST", "/board/columns", {"name": ["Sürüyor", "Bekliyor", "Bitti"][len(board["columns"]) - 1]})
    board = call("GET", "/board")
columns = [c["id"] for c in board["columns"]]
for i in range(have, count):
    task = call("POST", "/tasks", {"title": f"Görev {i + 1}: ıhlamur çiğ öğüt şişe", "subtasks": [{"title": "Alt adım"}]})
    if i % 4:
        call("PUT", f"/board/tasks/{task['item']['id']}", {"column_id": columns[i % 4]})
print("cards", sum(len(c["cards"]) for c in call("GET", "/board")["columns"]))
