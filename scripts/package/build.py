"""Build a fixed, private macOS VSIX using Python's standard ZIP writer."""
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
from xml.sax.saxutils import escape, quoteattr
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED


def command(*argv):
    return subprocess.check_output(argv, text=True).strip()


def digest(blob):
    return hashlib.sha256(blob).hexdigest()


def encode(value):
    return (json.dumps(value, sort_keys=True, indent=2) + "\n").encode()


def notices():
    rust = json.loads(command("cargo", "metadata", "--locked", "--offline",
                              "--format-version", "1", "--filter-platform", "aarch64-apple-darwin"))
    rows = ["Branchraft local build · third-party notices",
            "The inventory includes build-time Rust dependencies and bundled JavaScript packages.",
            "SQLite is compiled by libsqlite3-sys. The bundled SQLite amalgamation is public domain."]
    inventory = []

    def collect(package, base, origin):
        name, version, license_id = (package[key] for key in ("name", "version", "license"))
        files = sorted(p for p in base.iterdir() if p.is_file() and
                       re.match(r"(?i)^(licen[cs]e|copying|notice)", p.name))
        if not files or not license_id:
            raise ValueError(f"Missing notice for {name}")
        inventory.append(f"{origin} {name} {version} · {license_id}")
        for file in files:
            rows.extend([f"\n--- {origin} {name} {version} / {file.name} ---", file.read_text()])

    for package in rust["packages"]:
        if package["source"]:
            collect(package, Path(package["manifest_path"]).parent, "cargo")
    seen = set()
    pending = list(json.loads(Path("protocol/package.json").read_text())["dependencies"])
    while pending:
        name = pending.pop()
        if name in seen:
            continue
        seen.add(name)
        package_dir = Path("node_modules") / name
        package = json.loads((package_dir / "package.json").read_text())
        collect(package, package_dir, "npm")
        pending.extend(package.get("dependencies", {}))
    return ("\n".join(rows[:3] + [""] + sorted(inventory) + rows[3:]) + "\n").encode()


BINARIES = ("branchraft", "branchraftd", "branchraft-fixture-cli", "branchraft-mcp")
PAYLOAD = ("package.json", "media/branchraft.svg", "dist/host.cjs", "dist/panel.js", "dist/panel.css",
           *("dist/bin/" + name for name in BINARIES))
PLATFORM = "darwin-arm64"
BUNDLE = "branchraft-darwin-arm64.vsix"


def metadata(pkg):
    attr = lambda key: quoteattr(pkg[key])
    manifest = f"""<?xml version="1.0" encoding="utf-8"?>
<PackageManifest Version="2.0.0" xmlns="http://schemas.microsoft.com/developer/vsx-schema/2011">
  <Metadata>
    <Identity Id={attr("name")} Version={attr("version")} Language="en-US" Publisher={attr("publisher")} TargetPlatform="{PLATFORM}"/>
    <DisplayName>{escape(pkg["displayName"])}</DisplayName>
    <Description xml:space="preserve">{escape(pkg["description"])}</Description>
    <Properties>
      <Property Id="Microsoft.VisualStudio.Code.Engine" Value={quoteattr(pkg["engines"]["vscode"])}/>
      <Property Id="Microsoft.VisualStudio.Code.ExtensionKind" Value="workspace"/>
    </Properties>
  </Metadata>
  <Installation><InstallationTarget Id="Microsoft.VisualStudio.Code"/></Installation>
  <Dependencies/>
  <Assets>
    <Asset Type="Microsoft.VisualStudio.Code.Manifest" Path="extension/package.json" Addressable="true"/>
  </Assets>
</PackageManifest>"""
    mapping = {"json": "application/json", "vsixmanifest": "text/xml", "js": "text/javascript",
               "cjs": "text/javascript", "css": "text/css", "svg": "image/svg+xml",
               "txt": "text/plain", "html": "text/html"}
    types = ['<?xml version="1.0" encoding="utf-8"?>',
             '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">']
    types.extend(f'<Default Extension="{ext}" ContentType="{kind}"/>' for ext, kind in mapping.items())
    types.extend(f'<Override PartName="/extension/dist/bin/{b}" ContentType="application/octet-stream"/>'
                 for b in BINARIES)
    types.append("</Types>")
    return {"extension.vsixmanifest": manifest.encode(), "[Content_Types].xml": "\n".join(types).encode()}


def write_zip(target, files):
    with ZipFile(target, "x") as archive:
        for name, data in sorted(files.items()):
            if re.search(rb"(/Users/|/private/tmp/br-pkg\.|-----BEGIN (?:RSA |OPENSSH )?PRIVATE KEY-----"
                         rb"|gh[pousr]_[A-Za-z0-9]{32,}|sk-[A-Za-z0-9_-]{35,})", data):
                raise ValueError("Private path or credential marker in " + name)
            info = ZipInfo(name)
            info.create_system = 3
            info.external_attr = (0o100755 if name.startswith("extension/dist/bin/") else 0o100644) << 16
            archive.writestr(info, data, compress_type=ZIP_DEFLATED, compresslevel=6)


def main(sha, out):
    if not re.fullmatch(r"[0-9a-f]{40,64}", sha):
        raise ValueError("Missing revision")
    root = Path("extension")
    package = json.loads((root / "package.json").read_text())
    files = {}
    for name in PAYLOAD:
        path = root / name
        if path.resolve() != path.absolute() or not path.is_file():
            raise ValueError("Expected regular file " + name)
        files[name] = path.read_bytes()
    for binary in BINARIES:
        name = "dist/bin/" + binary
        if command("/usr/bin/lipo", "-archs", root / name) != "arm64":
            raise ValueError("Wrong binary platform")
        command("/usr/bin/codesign", "--verify", root / name)
        if files[name] != (Path("target/release") / binary).read_bytes():
            raise ValueError(f"{binary} was not built from this release")
        if digest(files[name]).encode() not in files["dist/host.cjs"]:
            raise ValueError(f"No host fingerprint for {binary}")
    files["ThirdPartyNotices.txt"] = notices()
    lib_notice = Path(command("rustc", "--print", "sysroot")) / "share/doc/rust/COPYRIGHT-library.html"
    files["RustLibraryNotices.html"] = lib_notice.read_bytes()
    migrations = sorted(Path("crates/store/migrations").glob("*.sql"))
    if [int(path.name[:3]) for path in migrations] != list(range(1, len(migrations) + 1)):
        raise ValueError("Check migration sequence")
    manifest = {
        "commit": sha, "platform": PLATFORM, "version": package["version"],
        "extension": package["publisher"] + "." + package["name"],
        "schema": {"wire": 1, "sqlite": len(migrations)},
        "toolchain": {program: command(program, "--version")
                      for program in ("rustc", "cargo", "node", "npm", "git", "/usr/bin/python3")},
        "sourceDigests": {name: digest(Path(name).read_bytes()) for name in
                          ("Cargo.lock", "package-lock.json", "protocol/v1.schema.json")},
        "files": {key: digest(data) for key, data in files.items()},
    }
    files["release.json"] = encode(manifest)
    payload = {"extension/" + key: data for key, data in files.items()}
    write_zip(out / BUNDLE, {**metadata(package), **payload})
    manifest["archiveSha256"] = digest((out / BUNDLE).read_bytes())
    (out / "release.json").write_bytes(encode(manifest))

    # Synthetic upgrade exercises replacement and forced offline downgrade.
    # Never export this scratch package.
    major, minor, patch = (int(x) for x in package["version"].split("."))
    package["version"] = f"{major}.{minor}.{patch + 1}"
    payload["extension/package.json"] = encode(package)
    del payload["extension/release.json"]
    write_zip(out / "upgrade-fixture.vsix", {**metadata(package), **payload})


if __name__ == "__main__":
    main(sys.argv[1], Path(sys.argv[2]))
