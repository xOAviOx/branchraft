"""Measure the installed fixture binaries with four PTYs and fresh socket clients."""
import base64
import json
import os
from pathlib import Path
import statistics
import subprocess
import sys
import time


def main(out, work):
    manifest = json.loads((out / "release.json").read_text())
    extension = next((work / "extensions").glob(manifest["extension"] + "-" + manifest["version"] + "*"))
    binaries = extension / "dist/bin"
    cli = binaries / "branchraft"
    home = work / "runtime"
    home.mkdir(mode=0o700)
    env = {"HOME": os.environ["HOME"], "TMPDIR": str(work), "BRANCHRAFT_HOME": str(home),
           "PATH": "/usr/bin:/bin"}
    timings = {"snapshot": [], "attach": [], "inputAndEcho": [], "reconnect": []}

    def call(*args):
        p = subprocess.run([cli, *args], env=env, stdin=subprocess.DEVNULL,
                           stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                           text=True, timeout=20, check=True)
        if args == ("pair",):
            return None
        row = json.loads(p.stdout)
        assert "error" not in row
        return row["result"]

    class Peer:
        def __init__(self):
            self.process = subprocess.Popen([cli, "rpc"], stdin=subprocess.PIPE,
                stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, env=env, text=True, bufsize=1)
            self.sequence = 0

        def request(self, method, params):
            self.sequence += 1
            request = {"method": method, "v": 1, "id": "p" + str(self.sequence),
                       "project": "p1", "params": params}
            start = time.monotonic()
            self.process.stdin.write(json.dumps(request) + "\n")
            self.process.stdin.flush()
            # The installed Rust client bounds each socket receive. The load
            # fixture sends one small frame at a time and checks every reply.
            line = self.process.stdout.readline()
            if not line:
                raise AssertionError("Installed RPC client ended early")
            frame = json.loads(line)
            if method == "term.input" and frame.get("error", {}).get("code") == "scope_busy":
                return None, round((time.monotonic() - start) * 1000, 3)
            assert "error" not in frame, method + " " + str(frame.get("error", {}).get("code"))
            return frame["result"], round((time.monotonic() - start) * 1000, 3)

        def close(self):
            self.process.stdin.close()
            try:
                self.process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                self.process.kill()
                self.process.wait()
            self.process.stdout.close()

    def start():
        process = subprocess.Popen([binaries / "branchraftd"], env=env,
            stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        deadline = time.monotonic() + 10
        while not (home / "br.sock").is_socket():
            assert process.poll() is None
            assert time.monotonic() < deadline
            time.sleep(0.02)
        return process

    call("pair")
    daemon = start()
    peers = []
    try:
        diagnostics = call("doctor")
        assert diagnostics["liveProviders"] is False and diagnostics["schema"] == manifest["schema"]["sqlite"]
        assert diagnostics["fixtureAvailable"] and diagnostics["projectTrusted"]
        assert diagnostics["arch"] == "aarch64" and diagnostics["version"] == manifest["version"]
        assert int(diagnostics["freeBytes"]) > 0
        runs = []
        for i in range(4):
            name = "a" + str(i)
            call("agent", "create", name, "Fixture " + str(i), "agent" + str(i))
            call("submit", "t" + str(i), "task" + str(i))
            receipt = call("run", "t" + str(i), name, "interactive", "run" + str(i))
            runs.append((receipt["run"], receipt["generation"]))
        deadline = time.monotonic() + 10
        while True:
            snap = call("snapshot")
            if all(row["state"] == "running" for row in snap["runs"]):
                break
            assert time.monotonic() < deadline
            time.sleep(0.02)
        assert len(snap["runs"]) == 4
        assert call("doctor")["active"] == 4
        total = 0
        for index, (run, generation) in enumerate(runs):
            peer = Peer()
            peers.append(peer)
            view, elapsed = peer.request("term.attach", {"run": run, "generation": generation})
            timings["attach"].append(elapsed)
            focused, _ = peer.request("term.focus", {"viewer": view["viewer"]})
            marker = "terminal_" + str(index) + "_final"
            data = (("fixture load " + "x" * 100 + "\n") * 32 + marker + "\n").encode()
            started = time.monotonic()
            offset = 0
            sequence = 1
            output = view["text"]
            while offset < len(data):
                written, _ = peer.request("term.input", {"viewer": view["viewer"], "lease": focused["lease"],
                    "seq": str(sequence), "bytes": base64.b64encode(data[offset:offset + 128]).decode()})
                if written is None:
                    assert time.monotonic() - started < 15
                    time.sleep(0.01)
                    peer.request("term.poll", {"viewer": view["viewer"]})
                    continue  # Explicit refusal accepted no bytes or sequence.
                accepted = written["accepted"]
                assert 0 < accepted <= len(data) - offset
                offset += accepted
                sequence += 1
                part, _ = peer.request("term.poll", {"viewer": view["viewer"]})
                if part["kind"] == "output":
                    output += base64.b64decode(part["bytes"]).decode("utf-8")
                elif part["kind"] == "redraw":
                    output = part["text"]
                time.sleep(0.002)
            total += offset
            deadline = time.monotonic() + 10
            while marker not in output:
                part, _ = peer.request("term.poll", {"viewer": view["viewer"]})
                if part["kind"] == "output":
                    output += base64.b64decode(part["bytes"]).decode("utf-8")
                elif part["kind"] == "redraw":
                    output = part["text"]
                else:
                    assert part["kind"] == "idle" and not part["closed"]
                    time.sleep(0.01)
                assert len(output) < 131072
                assert time.monotonic() < deadline
            timings["inputAndEcho"].append(round((time.monotonic() - started) * 1000, 3))
            peer.request("term.detach", {"viewer": view["viewer"]})
            peer.close()
            peers.remove(peer)
            reconnected = Peer()
            peers.append(reconnected)
            screen, elapsed = reconnected.request("term.attach", {"run": run, "generation": generation})
            timings["reconnect"].append(elapsed)
            assert screen["kind"] == "redraw" and marker in screen["text"]
            reconnected.request("term.detach", {"viewer": screen["viewer"]})
            reconnected.close()
            peers.remove(reconnected)
        for _ in range(12):
            begun = time.monotonic()
            snap = call("snapshot")
            timings["snapshot"].append(round((time.monotonic() - begun) * 1000, 3))
            assert len(snap["runs"]) == 4
        for i, (run, generation) in enumerate(runs):
            call("stop", run, str(generation), "stop" + str(i))
        deadline = time.monotonic() + 10
        while call("doctor")["active"]:
            assert time.monotonic() < deadline
            time.sleep(0.02)
        snap = call("snapshot")
        assert len(snap["runs"]) == 4 and all(row["state"] == "cancelled" for row in snap["runs"])
        call("shutdown")
        daemon.wait(timeout=10)
        daemon = start()
        restored = call("snapshot")
        assert restored["runs"] == snap["runs"]
        assert not restored["needsRecovery"]
        call("shutdown")
        daemon.wait(timeout=10)
        stats = {name: {"samples": len(values), "medianMs": round(statistics.median(values), 3),
                       "maxMs": max(values)} for name, values in timings.items()}
        evidence = {"platform": manifest["platform"], "commit": manifest["commit"],
                    "interactiveRuns": 4, "inputBytes": total, "snapshots": 12,
                    "detachedReconnects": 4, "runsAfterRestart": 4, "duplicateRuns": 0,
                    "liveProviders": False, "latency": stats,
                    "scope": "Installed CLI and daemon, trusted local fixture PTYs, one Mac sample. No UI benchmark."}
        (out / "performance.json").write_text(json.dumps(evidence, indent=2) + "\n")
        print("Installed fixture verified four terminal sessions, detach/reconnect and durable restart.", flush=True)
    finally:
        for peer in peers:
            peer.close()
        if daemon.poll() is None:
            daemon.kill()
            daemon.wait()


if __name__ == "__main__":
    main(Path(sys.argv[1]), Path(sys.argv[2]))
