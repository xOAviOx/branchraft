"""Exercise only the VS Code command-line installer in a disposable, offline profile."""
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
from xml.etree import ElementTree
from zipfile import ZipFile

CODE = "/Applications/Visual Studio Code.app/Contents/Resources/app/bin/code"
BUNDLE = "branchraft-darwin-arm64.vsix"


def main(out, work):
    profile = work / "editor-profile"
    extensions = work / "extensions"
    profile.mkdir()
    extensions.mkdir()

    def cli(*args):
        return subprocess.run(
            [CODE, "--user-data-dir", profile, "--extensions-dir", extensions,
             "--disable-updates", "--disable-telemetry", *args],
            stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, text=True,
            env={"HOME": os.environ["HOME"], "TMPDIR": str(work), "PATH": "/usr/bin:/bin"},
            timeout=60, check=True,
        ).stdout.strip()

    manifest = json.loads((out / "release.json").read_text())
    bundle = out / BUNDLE
    assert manifest.pop("archiveSha256") == sha256(bundle.read_bytes()).hexdigest()
    with ZipFile(bundle) as archive:
        files = manifest["files"]
        expected = {"[Content_Types].xml", "extension.vsixmanifest", "extension/release.json"}
        expected.update("extension/" + name for name in files)
        assert len(expected) == len(archive.namelist()) and expected == set(archive.namelist())
        assert archive.testzip() is None
        xml = ElementTree.fromstring(archive.read("extension.vsixmanifest"))
        identity = xml.find(".//{*}Identity").attrib
        assert identity["TargetPlatform"] == manifest["platform"] == "darwin-arm64"
        assert identity["Publisher"] + "." + identity["Id"] == manifest["extension"]
        assert json.loads(archive.read("extension/release.json")) == manifest
        for name, digest in files.items():
            assert sha256(archive.read("extension/" + name)).hexdigest() == digest, name
        package = json.loads(archive.read("extension/package.json"))
    with ZipFile(out / "upgrade-fixture.vsix") as archive:
        upgrade = json.loads(archive.read("extension/package.json"))["version"]
    product = manifest["extension"]
    version = manifest["version"]

    def install(file, target):
        cli("--install-extension", file, "--force")
        assert cli("--list-extensions", "--show-versions").splitlines() == [product + "@" + target]
        installed = extensions / (product + "-" + target)
        metadata = json.loads((installed / "package.json").read_text())
        metadata.pop("__metadata", None)
        assert metadata == dict(package, version=target)
        for name, digest in files.items():
            if name == "package.json":
                continue  # The CLI rewrites package JSON with installation metadata.
            path = installed / name
            assert path.is_file() and path.resolve() == path
            assert sha256(path.read_bytes()).hexdigest() == digest, name
            if name.startswith("dist/bin/"):
                assert os.access(path, os.X_OK)
        if target == version:
            assert json.loads((installed / "release.json").read_text()) == manifest

    assert not cli("--list-extensions")
    install(bundle, version)
    install(out / "upgrade-fixture.vsix", upgrade)
    install(bundle, version)
    evidence = {
        "vscode": cli("--version").splitlines()[0], "extension": product,
        "installedVersions": [version, upgrade, version], "syntheticUpgrade": True,
        "verifiedFiles": len(files), "cleanProfile": True,
    }
    (out / "install.json").write_text(json.dumps(evidence, indent=2) + "\n")
    print("Verified clean CLI install, synthetic upgrade and local rollback.", flush=True)


if __name__ == "__main__":
    main(Path(sys.argv[1]), Path(sys.argv[2]))
