#!/usr/bin/env python3
"""Conservative repository maintenance. No source, release or deployment mutation."""
import argparse
import datetime as dt
import json
import os
import subprocess
import urllib.request
from collections import defaultdict

REPO = "feriprasetio/aureka-rsudssma"
BASE = "https://api.github.com/repos/" + REPO
PREVIEW_NAMES = {"aureka-rust-foundation-preview", "aureka-pages-validated-preview", "frontend-format-patch"}
KEEP_LATEST = 10
BRANCH_DAYS = 2
ARTIFACT_DAYS = 3
MAX_BRANCHES = 100
MAX_ARTIFACTS = 100

def api(path, method="GET"):
    req = urllib.request.Request(BASE + path, method=method, headers={
        "Authorization": "Bearer " + os.environ["GH_TOKEN"],
        "Accept": "application/vnd.github+json",
        "X-GitHub-Api-Version": "2022-11-28",
    })
    with urllib.request.urlopen(req, timeout=30) as response:
        raw = response.read()
        return json.loads(raw) if raw else None

def pages(path, field=None):
    out = []
    for page in range(1, 101):
        data = api(path + ("&" if "?" in path else "?") + f"per_page=100&page={page}")
        batch = data[field] if field else data
        out.extend(batch)
        if len(batch) < 100:
            return out
    raise RuntimeError("Incomplete inventory; aborting without further changes")

def age(value, now):
    return now - dt.datetime.fromisoformat(value.replace("Z", "+00:00"))

def preserved_name(name):
    return name in {"main", "master", "develop", "production", "staging", "gh-pages"} or name.startswith(
        ("release/", "hotfix/", "production/"))

def branch_candidate(branch, prs, active, now):
    name = branch["name"]
    if branch.get("protected") or preserved_name(name) or name in active:
        return None
    matches = [p for p in prs if p["head"]["ref"] == name and p["head"].get("repo")
               and p["head"]["repo"]["full_name"].lower() == REPO.lower()]
    if not matches:
        return None
    newest = max(matches, key=lambda p: p["number"])
    if not newest.get("merged_at") or not newest.get("merge_commit_sha"):
        return None
    if newest["base"]["ref"] != "main" or newest["head"]["sha"] != branch["commit"]["sha"]:
        return None
    if age(newest["merged_at"], now) < dt.timedelta(days=BRANCH_DAYS):
        return None
    return newest

def artifact_candidates(artifacts, active, closed, now):
    by_name = defaultdict(list)
    for a in artifacts:
        if a["name"] in PREVIEW_NAMES and not a.get("expired"):
            by_name[a["name"]].append(a)
    for group in by_name.values():
        for a in sorted(group, key=lambda a: (a["created_at"], a["id"]), reverse=True)[KEEP_LATEST:]:
            run = a.get("workflow_run") or {}
            name = run.get("head_branch")
            if not name or preserved_name(name) or name in active or name not in closed:
                continue
            if age(a["created_at"], now) >= dt.timedelta(days=ARTIFACT_DAYS):
                yield a

def command(*args):
    return subprocess.run(args, text=True, capture_output=True, check=False)

def self_test():
    now = dt.datetime(2026, 12, 15, tzinfo=dt.timezone.utc)
    b = {"name":"feature/old", "commit":{"sha":"abc"}, "protected":False}
    p = {"number":1,"head":{"ref":b["name"],"sha":"abc","repo":{"full_name":REPO}},
         "base":{"ref":"main"},"merged_at":"2026-12-10T00:00:00Z","merge_commit_sha":"def"}
    assert branch_candidate(b,[p],set(),now) == p
    assert branch_candidate(b,[p],{b["name"]},now) is None
    assert branch_candidate({**b,"protected":True},[p],set(),now) is None
    assert branch_candidate({**b,"commit":{"sha":"changed"}},[p],set(),now) is None
    assert branch_candidate(b,[p,{**p,"number":2,"merged_at":None}],set(),now) is None
    assert branch_candidate(b,[{**p,"merged_at":"2026-12-14T00:00:00Z"}],set(),now) is None
    assert preserved_name("release/v1") and preserved_name("main")
    a = [{"name":"frontend-format-patch","id":i,"created_at":"2026-12-01T00:00:00Z",
          "workflow_run":{"head_branch":b["name"]}} for i in range(12)]
    assert len(list(artifact_candidates(a,set(),{b["name"]},now))) == 2
    assert not list(artifact_candidates(a,{b["name"]},{b["name"]},now))
    assert not list(artifact_candidates([{**x,"name":"github-pages"} for x in a],set(),{b["name"]},now))
    print("Repository hygiene policy tests passed")

def main(apply):
    env_repo = os.environ.get("GITHUB_REPOSITORY", "").lower()
    if env_repo:
        if env_repo != REPO.lower():
            raise RuntimeError("Unexpected repository")
    else:
        origin = command("git", "remote", "get-url", "origin").stdout.strip().lower()
        if "aureka-rsudssma" not in origin:
            raise RuntimeError("Unexpected repository")
    if apply and (os.environ.get("GITHUB_REF") != "refs/heads/main" or
                  os.environ.get("GITHUB_EVENT_NAME") not in {"push","schedule","workflow_dispatch"}):
        raise RuntimeError("Deletion requires trusted main execution")
    now = dt.datetime.now(dt.timezone.utc)
    branches = pages("/branches")
    prs = pages("/pulls?state=all")
    artifacts = pages("/actions/artifacts", "artifacts")
    active = {p[side]["ref"] for p in prs if p["state"]=="open" for side in ("base","head")}
    closed = {p["head"]["ref"] for p in prs if p["state"]=="closed" and p["head"].get("repo")
              and p["head"]["repo"]["full_name"].lower()==REPO.lower()}
    eligible_branches = []
    for b in branches:
        p = branch_candidate(b,prs,active,now)
        if not p:
            continue
        if command("git","merge-base","--is-ancestor",p["merge_commit_sha"],"HEAD").returncode != 0:
            continue
        # Preserve any branch explicitly referenced by the current tracked source/docs/CI.
        if command("git","grep","-F","-q","-e",b["name"],"--",".").returncode != 1:
            continue
        eligible_branches.append(b)
    eligible_artifacts = list(artifact_candidates(artifacts,active,closed,now))
    print(f"Inventory: {len(branches)} branches; {len(prs)} PRs; {len(artifacts)} artifacts")
    print(f"Candidates: {len(eligible_branches)} branches; {len(eligible_artifacts)} preview artifacts; apply={apply}")
    for b in eligible_branches[:MAX_BRANCHES]:
        name, sha = b["name"], b["commit"]["sha"]
        print("Branch candidate:", repr(name), sha)
        if apply:
            # Recheck current open PRs and ref protection. A lease prevents deleting an updated ref.
            current = pages("/pulls?state=open")
            if any(p[s]["ref"]==name for p in current for s in ("head","base")):
                continue
            from urllib.parse import quote
            fresh = api("/branches/"+quote(name,safe=""))
            if fresh.get("protected") or fresh["commit"]["sha"]!=sha:
                continue
            ref = "refs/heads/" + name
            result = command("git","push",f"--force-with-lease={ref}:{sha}","origin",":"+ref)
            if result.returncode != 0:
                raise RuntimeError("Ref deletion rejected; stopping: "+repr(name))
            print("Deleted merged branch:",repr(name))
    for a in eligible_artifacts[:MAX_ARTIFACTS]:
        print("Preview candidate:",a["id"],a["name"],a.get("size_in_bytes",0))
        if apply:
            run = api("/actions/runs/"+str(a["workflow_run"]["id"]))
            if run.get("status")!="completed" or run.get("event")!="pull_request":
                continue
            current = pages("/pulls?state=open")
            if any(p[s]["ref"]==run.get("head_branch") for p in current for s in ("head","base")):
                continue
            if run.get("head_branch")!=a["workflow_run"]["head_branch"]:
                continue
            api("/actions/artifacts/"+str(a["id"]),"DELETE")
            print("Deleted old preview artifact:",a["id"])

if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--apply",action="store_true")
    parser.add_argument("--self-test",action="store_true")
    args = parser.parse_args()
    if args.self_test:
        self_test()
    else:
        main(args.apply)
