#!/usr/bin/env python3
"""Fails when an allowed difference is owned by a closed issue (#260).

Every entry and shim in the files of parity/allowed/ names an owner: the issue that tracks
removing the difference. A closed owner means nothing tracks it any more, so the difference stays
allowed with nobody looking at it. This check asks GitHub for the state of each owner and lists the
entries whose owner is closed, with the closed issue's open parent epic where it has one.

Usage: python3 tools/check_owners.py [path/to/file.json ...]
Without paths it checks every file of parity/allowed/ and parity/allowed_lint.json.
Reads GH_TOKEN or GITHUB_TOKEN when set (an anonymous request works for a public repository, with a
lower rate limit). The default repository for "#12" owners is rock3r/ruwel.
"""
import json
import os
import pathlib
import re
import sys
import urllib.error
import urllib.request

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import allowed_files  # noqa: E402

REPO = "rock3r/ruwel"
ROOT = pathlib.Path(__file__).resolve().parent.parent


def owners(allowed):
    """{owner reference: [entry or shim id, ...]} for every entry and shim of `allowed`."""
    out = {}
    for item in (allowed.get("entries") or []) + (allowed.get("shims") or []):
        out.setdefault(item["owner"], []).append(item["id"])
    return out


def split(ref, default_repo=REPO):
    """("owner/repo", number) of an owner reference: "#12" or "owner/repo#12"."""
    m = re.fullmatch(r"(?:([\w.-]+/[\w.-]+))?#(\d+)", ref)
    if not m:
        raise ValueError(f"not an issue reference: {ref!r}")
    return (m.group(1) or default_repo, int(m.group(2)))


def github(path, token=None, urlopen=urllib.request.urlopen):
    """The JSON GitHub's REST API returns for `path`, or None when it answers 404.

    A workflow's GITHUB_TOKEN reads issues only with the `issues: read` permission, and only in its
    own repository. When GitHub refuses the token (401 or 403), the request is made again without
    it, which works for any public repository, such as Rune's for an "anomalyco/rune#107" owner."""
    def get(with_token):
        req = urllib.request.Request(f"https://api.github.com/{path}",
                                     headers={"Accept": "application/vnd.github+json", "User-Agent": "ruwel-check-owners"})
        if with_token:
            req.add_header("Authorization", f"Bearer {token}")
        with urlopen(req, timeout=30) as r:
            return json.load(r)

    try:
        try:
            return get(bool(token))
        except urllib.error.HTTPError as e:
            if not (token and e.code in (401, 403)):
                raise
            return get(False)
    except urllib.error.HTTPError as e:
        if e.code == 404:
            return None
        body = e.read().decode("utf-8", "replace")[:300] if e.fp else ""
        raise RuntimeError(f"GitHub answered {e.code} {e.reason} for {path}: {body}") from e


def check(allowed, fetch):
    """The lines that report each closed or missing owner, and its entries; empty when all are open.
    `fetch(path)` returns GitHub's JSON for an API path, or None for 404."""
    problems = []
    for ref, ids in sorted(owners(allowed).items()):
        repo, number = split(ref)
        issue = fetch(f"repos/{repo}/issues/{number}")
        if issue is None:
            problems.append(f"{ref} does not exist; it owns: {', '.join(ids)}")
            continue
        if issue.get("state") == "open":
            continue
        parent = fetch(f"repos/{repo}/issues/{number}/parent")
        hint = ""
        if parent and parent.get("state") == "open":
            hint = f" Its parent #{parent['number']} ({parent['title']}) is open."
        problems.append(f"{ref} ({issue.get('title', '')}) is closed; it owns: {', '.join(ids)}.{hint}")
    return problems


def main(argv):
    paths = [pathlib.Path(p) for p in argv[1:]] if len(argv) > 1 else [
        *(ROOT / p for p in allowed_files.paths(ROOT)),
        ROOT / "parity/allowed_lint.json",
    ]
    token = os.environ.get("GH_TOKEN") or os.environ.get("GITHUB_TOKEN")
    cache = {}

    def cached_github(api_path):
        if api_path not in cache:
            cache[api_path] = github(api_path, token)
        return cache[api_path]

    rc = 0
    for path in paths:
        problems = check(json.loads(path.read_text()), cached_github)
        name = path.relative_to(ROOT) if path.is_relative_to(ROOT) else path
        if not problems:
            print(f"every owner in {name} is an open issue")
            continue
        rc = 1
        print(f"{len(problems)} owners in {name} are not open issues. Move their entries to an open issue:")
        for line in problems:
            print(f"- {line}")
    return rc


if __name__ == "__main__":
    sys.exit(main(sys.argv))
