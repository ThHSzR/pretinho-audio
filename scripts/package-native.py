"""Build native desktop distributions without Node.js or Electron."""
import hashlib
import json
import os
import platform
import plistlib
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile
import time
import tomllib
import urllib.request
import zipfile

ROOT = Path(__file__).resolve().parent.parent
DIST = ROOT / "native-dist"
with (ROOT / "Cargo.toml").open("rb") as manifest:
    VERSION = tomllib.load(manifest)["package"]["version"]
SYSTEM = platform.system()
ARCH = "arm64" if platform.machine().lower() in ("arm64", "aarch64") else "x64"

def run(*args, **kwargs):
    print("+", *map(str, args), flush=True)
    subprocess.run(list(map(str, args)), check=True, **kwargs)

def binary():
    if os.environ.get("PRETINHO_BINARY"):
        return Path(os.environ["PRETINHO_BINARY"]).resolve()
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
    triple = os.environ.get("CARGO_BUILD_TARGET")
    if triple:
        target /= triple
    return target / "release" / ("pretinho-audio.exe" if SYSTEM == "Windows" else "pretinho-audio")

def bundle(destination, executable_name, tools_directory=None):
    destination.mkdir(parents=True, exist_ok=True)
    shutil.copy2(binary(), destination / executable_name)
    ext = ".exe" if SYSTEM == "Windows" else ""
    tools = tools_directory or destination / "bin"
    tools.mkdir(parents=True, exist_ok=True)
    names = [f"{name}{ext}" for name in ("yt-dlp", "ffmpeg", "ffprobe", "qjs")]
    names += ["versions.json", "yt-dlp-THIRD-PARTY-LICENSES.txt", "QuickJS-LICENSE.txt", "FFmpeg-BINARY.LICENSE", "FFmpeg-BINARY.README"]
    for name in names:
        shutil.copy2(ROOT / "bin" / name, tools / name)
    for name in ("LICENSE", "THIRD-PARTY-NOTICES.md"):
        shutil.copy2(ROOT / name, destination / name)
    shutil.copy2(ROOT / "assets/licenses/Rust-LICENSE-MIT.txt", destination / "Rust-LICENSE-MIT.txt")
    metadata = json.loads(subprocess.check_output(["cargo", "metadata", "--locked", "--format-version=1"], cwd=ROOT))
    with zipfile.ZipFile(destination / "licenses.zip", "w", zipfile.ZIP_DEFLATED, strict_timestamps=False) as licenses:
        inventory = []
        for package in metadata["packages"]:
            inventory.append({k: package.get(k) for k in ("name", "version", "license", "repository")})
            if Path(package["manifest_path"]).resolve() == (ROOT / "Cargo.toml").resolve():
                continue
            source = Path(package["manifest_path"]).parent
            for file in source.rglob("*"):
                if file.is_file() and file.name.lower().startswith(("license", "copying", "notice", "ofl")):
                    licenses.write(file, Path(package["name"] + "-" + package["version"]) / file.relative_to(source))
        licenses.writestr("inventory.json", json.dumps(inventory, indent=2))

def zip_folder(source, target):
    with zipfile.ZipFile(target, "w", zipfile.ZIP_DEFLATED, compresslevel=6, strict_timestamps=False) as archive:
        for file in source.rglob("*"):
            if file.is_file():
                archive.write(file, file.relative_to(source.parent))

def fetch(url):
    req = urllib.request.Request(url, headers={"User-Agent": "PretinhoAudio-native-build"})
    with urllib.request.urlopen(req, timeout=180) as r:
        return r.read()

def windows():
    folder = DIST / f"Pretinho-Audio-{VERSION}-Windows-{ARCH}"
    bundle(folder, "Pretinho Audio.exe")
    shutil.copy2(ROOT / "assets/icon.ico", folder / "icon.ico")
    zip_folder(folder, DIST / (folder.name + ".zip"))
    nsis = os.environ.get("MAKENSIS") or shutil.which("makensis")
    if not nsis:
        normal = Path(os.environ.get("ProgramFiles(x86)", "C:/Program Files (x86)")) / "NSIS/makensis.exe"
        if normal.exists():
            nsis = str(normal)
    if not nsis:
        raise RuntimeError("NSIS não encontrado. Defina MAKENSIS ou instale NSIS no ambiente de compilação.")
    script = DIST / "native-installer-utf8.nsi"
    script.write_text((ROOT / "assets/native-installer.nsi").read_text(encoding="utf-8"), encoding="utf-8-sig")
    run(nsis, f"/DPROJECT_DIR={ROOT}", f"/DAPP_VERSION={VERSION}", f"/DBUNDLE_DIR={folder}", f"/DOUTPUT_FILE={DIST / (folder.name + '-Setup.exe')}", script)

def macos():
    stage = DIST / f"mac-stage-{ARCH}"
    app = stage / "Pretinho Audio.app"
    mac = app / "Contents/MacOS"
    resources = app / "Contents/Resources"
    resources.mkdir(parents=True, exist_ok=True)
    bundle(mac, "Pretinho Audio", resources / "bin")
    iconset = DIST / "AppIcon.iconset"
    iconset.mkdir(exist_ok=True)
    for size in (16, 32, 128, 256, 512):
        for scale in (1, 2):
            name = f"icon_{size}x{size}{'@2x' if scale == 2 else ''}.png"
            run("sips", "-z", size * scale, size * scale, ROOT / "assets/icon.png", "--out", iconset / name)
    run("iconutil", "-c", "icns", iconset, "-o", resources / "AppIcon.icns")
    info = {"CFBundleName": "Pretinho Audio", "CFBundleDisplayName": "Pretinho Audio", "CFBundleIdentifier": "br.eng.thsouza.pretinhoaudio", "CFBundleExecutable": "Pretinho Audio", "CFBundleIconFile": "AppIcon", "CFBundlePackageType": "APPL", "CFBundleShortVersionString": VERSION, "CFBundleVersion": VERSION, "NSHighResolutionCapable": True, "LSMinimumSystemVersion": "12.0"}
    with (app / "Contents/Info.plist").open("wb") as f:
        plistlib.dump(info, f)
    run("codesign", "--force", "--deep", "--sign", "-", app)
    if not (stage / "Applications").is_symlink():
        (stage / "Applications").symlink_to("/Applications", target_is_directory=True)
    name = f"Pretinho-Audio-{VERSION}-macOS-{ARCH}"
    run("ditto", "-c", "-k", "--keepParent", app, DIST / (name + ".zip"))
    command = ["hdiutil", "create", "-volname", "Pretinho Audio", "-srcfolder", str(stage), "-fs", "HFS+", "-format", "UDZO", "-ov", str(DIST / (name + ".dmg"))]
    for attempt in range(3):
        result = subprocess.run(command, capture_output=True, text=True, timeout=180)
        print(result.stdout, result.stderr, flush=True)
        if result.returncode == 0:
            break
        # DiskImagesHelper can briefly hold a new image on hosted macOS runners.
        if "Resource busy" not in result.stderr or attempt == 2:
            result.check_returncode()
        time.sleep(3 * (attempt + 1))

def linux():
    name = f"Pretinho-Audio-{VERSION}-Linux-{ARCH}"
    portable = DIST / name
    bundle(portable, "pretinho-audio")
    with tarfile.open(DIST / (name + ".tar.gz"), "w:gz") as archive:
        archive.add(portable, arcname=name)
    deb = DIST / f"deb-stage-{ARCH}"
    lib = deb / "usr/lib/pretinho-audio"
    shutil.copytree(portable, lib, dirs_exist_ok=True)
    (deb / "usr/bin").mkdir(parents=True, exist_ok=True)
    if not (deb / "usr/bin/pretinho-audio").is_symlink():
        (deb / "usr/bin/pretinho-audio").symlink_to("../lib/pretinho-audio/pretinho-audio")
    desktop = "[Desktop Entry]\nType=Application\nName=Pretinho Audio\nComment=Baixar, converter e organizar áudio\nExec=pretinho-audio\nIcon=pretinho-audio\nTerminal=false\nCategories=AudioVideo;Audio;\nKeywords=audio;mp3;music;converter;\n"
    (deb / "usr/share/applications").mkdir(parents=True, exist_ok=True)
    (deb / "usr/share/applications/pretinho-audio.desktop").write_text(desktop, encoding="utf-8")
    icons = deb / "usr/share/icons/hicolor/256x256/apps"
    icons.mkdir(parents=True, exist_ok=True)
    shutil.copy2(ROOT / "assets/icon.png", icons / "pretinho-audio.png")
    control = deb / "DEBIAN"
    control.mkdir(exist_ok=True)
    (control / "control").write_text(f"Package: pretinho-audio\nVersion: {VERSION}\nArchitecture: {'amd64' if ARCH == 'x64' else 'arm64'}\nSection: sound\nPriority: optional\nMaintainer: ThHSzR <189394554+ThHSzR@users.noreply.github.com>\nDepends: libasound2 | libasound2t64, libx11-6, libxkbcommon0, libxkbcommon-x11-0, libegl1, libgl1\nDescription: Downloads e conversão local de áudio em aplicativo Rust nativo.\n", encoding="utf-8")
    run("dpkg-deb", "--root-owner-group", "--build", deb, DIST / (name + ".deb"))
    appdir = DIST / f"AppDir-{ARCH}"
    shutil.copytree(portable, appdir, dirs_exist_ok=True)
    shutil.copy2(ROOT / "assets/icon.png", appdir / "pretinho-audio.png")
    (appdir / "pretinho-audio.desktop").write_text(desktop, encoding="utf-8")
    launcher = appdir / "AppRun"
    launcher.write_text('#!/bin/sh\nHERE="${APPDIR:-$(dirname "$(readlink -f "$0")")}"\nexec "$HERE/pretinho-audio" "$@"\n')
    launcher.chmod(0o755)
    tool_name = "appimagetool-x86_64.AppImage" if ARCH == "x64" else "appimagetool-aarch64.AppImage"
    data = fetch("https://github.com/AppImage/appimagetool/releases/download/1.9.1/" + tool_name)
    expected = {"x64": "ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0", "arm64": "f0837e7448a0c1e4e650a93bb3e85802546e60654ef287576f46c71c126a9158"}[ARCH]
    if expected != hashlib.sha256(data).hexdigest():
        raise RuntimeError("Checksum appimagetool inválido")
    tool = DIST / tool_name
    tool.write_bytes(data)
    tool.chmod(0o755)
    env = dict(os.environ, ARCH="x86_64" if ARCH == "x64" else "aarch64", APPIMAGE_EXTRACT_AND_RUN="1")
    run(tool, appdir, DIST / (name + ".AppImage"), env=env)
    tool.unlink()

def main():
    if not binary().is_file():
        raise RuntimeError("Compile cargo build --release antes de empacotar.")
    DIST.mkdir(exist_ok=True)
    if SYSTEM == "Windows": windows()
    elif SYSTEM == "Darwin": macos()
    elif SYSTEM == "Linux": linux()
    else: raise RuntimeError("Sistema não suportado")
    print("Pacotes prontos em", DIST)

if __name__ == "__main__":
    main()
