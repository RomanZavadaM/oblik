"""Обирає наступну ревізію Oblik за вже виданими мітками."""
import os
import re
import subprocess

TAG = re.compile(r"v(0|[1-9]\d*)\.(0|[1-9]\d*)-r([1-9]|10)")


def next_revision(tags):
    versions = [(0, 9, 0)]
    for tag in tags:
        match = TAG.fullmatch(tag)
        if match:
            versions.append(tuple(map(int, match.groups())))
    major, minor, revision = max(versions)
    if revision == 10:
        minor += 1
        revision = 0
    revision += 1
    # Інсталятори потребують числової версії, у вікні й тегу — звична ревізія.
    return f"{major}.{minor}-r{revision}", f"{major}.{minor}.{revision}"


def check():
    assert next_revision(["v0.8.1", "v0.8.1-test.193"]) == ("0.9-r1", "0.9.1")
    assert next_revision(["v0.9-r9", "v0.9-r2"]) == ("0.9-r10", "0.9.10")
    assert next_revision(["v0.9-r10"]) == ("0.10-r1", "0.10.1")
    assert next_revision(["v0.10-r1", "v0.9-r10"]) == ("0.10-r2", "0.10.2")
    assert next_revision(["v0.10-r10"]) == ("0.11-r1", "0.11.1")


if __name__ == "__main__":
    check()
    refs = subprocess.check_output(
        ["git", "ls-remote", "--tags", "--refs", "origin"], text=True
    )
    tags = [line.split("refs/tags/", 1)[1] for line in refs.splitlines()]
    display, numeric = next_revision(tags)
    print(display, numeric)
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as out:
        print(f"display={display}", file=out)
        print(f"numeric={numeric}", file=out)
