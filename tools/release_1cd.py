"""Перенести зібрані Windows-утиліти з Actions до відповідного тестового випуску."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import zipfile


def api(path):
    return json.loads(subprocess.check_output(["gh", "api", "repos/{owner}/{repo}/" + path]))


def publish(tag, run, commit):
    release = api(f"releases/tags/{tag}")
    if not release["prerelease"] or release["target_commitish"] != commit:
        raise RuntimeError(f"{tag}: не збігається коміт тестової збірки")
    items = api(f"actions/runs/{run}/artifacts")["artifacts"]
    tools = [a for a in items if a["name"] == "tools-1cd-windows"]
    if not tools:
        if any(a["name"] == "oblik-Windows" for a in items):
            raise RuntimeError(f"{tag}: відсутній архів утиліт Windows")
        print(f"{tag}: збірка Windows відсутня")
        return
    item, = tools
    if item["expired"] or item["workflow_run"]["head_sha"] != commit:
        raise RuntimeError(f"{tag}: архів прострочений або з іншого коміту")
    name = f"Oblik-{tag[1:]}_windows-x64-tools-1cd.zip"
    with tempfile.TemporaryDirectory() as tmp:
        package = Path(tmp) / name
        with package.open("wb") as out:
            subprocess.run(["gh", "api", f"repos/{{owner}}/{{repo}}/actions/artifacts/{item['id']}/zip"],
                           stdout=out, check=True)
        digest = hashlib.sha256(package.read_bytes()).hexdigest()
        if item["digest"] != "sha256:" + digest:
            raise RuntimeError(f"{tag}: контрольна сума ZIP не збігається")
        expected = set("describe show patch setnum insert clone export post verify import bench make cashbook".split())
        with zipfile.ZipFile(package) as archive:
            if sorted(archive.namelist()) != sorted(n + ".exe" for n in expected) or archive.testzip():
                raise RuntimeError(f"{tag}: перевірте склад утиліт")
        checksum = Path(tmp) / (name + ".sha256")
        checksum.write_text(f"{digest}  {name}\n", encoding="ascii")
        for file in (package, checksum):
            if not any(a["name"] == file.name for a in release["assets"]):
                subprocess.run(["gh", "release", "upload", tag, str(file)], check=True)
        assets = {a["name"]: a["digest"] for a in api(f"releases/tags/{tag}")["assets"]}
        for file in (package, checksum):
            if assets[file.name] != "sha256:" + hashlib.sha256(file.read_bytes()).hexdigest():
                raise RuntimeError(f"{tag}: невірна сума опублікованого файла")
        print(tag, name, digest)


if __name__ == "__main__":
    publish(*sys.argv[1:])
    # Одноразове перенесення вже зібраних пакетів без зміни тегів.
    if sys.argv[1] == "v0.8.1-test.178":
        publish("v0.8.1-test.176", "49233279961", "c03192d63fae2c8ae3145d95b73107396aa766dc")
        publish("v0.8.1-test.177", "49235515914", "394387bb008415cea5c92b035e86128f3c7c8ffe")
        publish("v0.8.1-test.175", "49232995581", "91fae1406990b1b719b03c0080f311043728dd06")
