"""Match unresolved platform jobs to the original Queuekeeper landing and its local Codex session."""
import fcntl
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time

# A repair that stops making progress must not suppress the next investigation indefinitely.
LEASE = 3600
PLATFORMS = ("Android", "Windows")


def command(*args):
    return subprocess.run(args, check=True, capture_output=True, text=True, timeout=60).stdout.strip()


def directory():
    root = Path(command("git", "rev-parse", "--path-format=absolute", "--git-common-dir")) / "platform-watch"
    root.mkdir(mode=0o700, exist_ok=True)
    return root


def register(tip):
    thread = os.environ.get("CODEX_THREAD_ID")
    if thread:
        (directory() / f"owner-{tip}").write_text(thread)


def holder(sha):
    path = directory() / f"claim-{sha}"
    if path.exists():
        record = json.loads(path.read_text())
        if time.time() - record["updated"] < LEASE:
            return record["thread"]
    return None


def claim(sha):
    if not re.fullmatch("[0-9a-f]{40}", sha):
        raise SystemExit("Use the first failed push's full SHA")
    thread = os.environ.get("CODEX_THREAD_ID")
    if not thread:
        raise SystemExit("Claim from the session that will repair the failure")
    with (directory() / "lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        if holder(sha) not in (None, thread):
            raise SystemExit("Another session has claimed this repair")
        claim_file = directory() / f"claim-{sha}"
        temp = claim_file.with_suffix(".tmp")
        temp.write_text(json.dumps({"thread": thread, "updated": time.time()}))
        temp.replace(claim_file)


def owners(sha, events):
    # A single push can contain multiple entries. The submitted tip survives a queue rebase.
    matches = []
    for event in events:
        if event.get("landedTip") == sha or event.get("landedAs") == sha:
            try:
                result = json.loads(command("qk", "queue", "result", event["entry"], "--json"))
            except subprocess.CalledProcessError:
                # A pruned entry must still reach the replacement session.
                result = {"branch": None}
            path = directory() / f"owner-{event['tip']}"
            matches.append((result["branch"], path.read_text().strip() if path.exists() else None))
    return matches


def jobs(run):
    response = api(f"actions/runs/{run}/jobs?per_page=100")
    if len(response["jobs"]) != response["total_count"]:
        raise SystemExit(f"Incomplete GitHub job list for {run}")
    return {job["name"]: job["conclusion"] for job in response["jobs"]}


def api(path):
    return json.loads(command("gh", "api", f"repos/vocaro/math-motif/{path}"))


def failures(runs, read_jobs):
    """Newest push first. A canceled replacement or an unfinished run cannot clear an incident."""
    incidents = {}
    for platform in PLATFORMS:
        active = {}
        for name, run, sha, conclusion in runs:
            if name != platform or conclusion in (None, "cancelled", "skipped"):
                continue
            if conclusion == "success":
                break
            results = read_jobs(run)
            failed = {job for job, result in results.items() if result in ("failure", "timed_out")}
            if not active:
                if not failed:
                    # The workflow can fail before starting any job.
                    failed = {platform}
                active = {job: (sha, run) for job in failed}
            else:
                for job, (first, latest) in list(active.items()):
                    if job in failed:
                        active[job] = (sha, latest)
                    elif results.get(job) == "success" or job == platform:
                        incidents.setdefault(first, {})[job] = latest
                        del active[job]
                if not active:
                    break
        for job, (first, latest) in active.items():
            incidents.setdefault(first, {})[job] = latest
    return incidents


def scan():
    runs = []
    for platform in PLATFORMS:
        path = f"actions/workflows/{platform.lower()}.yml/runs?event=push&branch=main&per_page=100"
        history = api(path)["workflow_runs"]
        if not history:
            raise SystemExit(f"No {platform} push history")
        for run in sorted(history, key=lambda item: item["run_number"], reverse=True):
            runs.append((platform, run["id"], run["head_sha"], run["conclusion"]))
    incidents = failures(runs, jobs)
    if not incidents:
        return []
    events = [json.loads(line) for line in command("qk", "queue", "events", "--kind", "entry.landed", "--json").splitlines()]
    return [dict(first=sha, jobs=failed, owners=owners(sha, events), claimed_by=holder(sha))
            for sha, failed in incidents.items()]


if __name__ == "__main__":
    args = sys.argv[1:]
    if args == ["register"]:
        register(command("git", "rev-parse", "HEAD"))
    elif len(args) == 2 and args[0] == "claim":
        claim(args[1])
    elif not args:
        print(json.dumps(scan()))
    else:
        sys.exit("usage: platform_watch.py [register | claim SHA]")
