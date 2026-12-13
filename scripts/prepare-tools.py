"""Prepare pinned auxiliary executables. Python is needed only to build packages."""
import gzip
import hashlib
import json
import os
import platform
from pathlib import Path
import urllib.request

ROOT = Path(__file__).resolve().parent.parent
BIN = ROOT / "bin"
YTDLP = "2026.12.12"
QJS = "v0.18.0"
QJS_HASHES = {
    "qjs-windows-x86_64.exe": "ff03398d74ea6e6bd3a8e58058f7003225abcac229d7d57775b7aaae812a49c7",
    "qjs-linux-x86_64": "85ded23b9fabe8c1644fc40a8d2bbdd71157affcbd807359c618cc717ee24d7d",
    "qjs-linux-aarch64": "2c005c7171424a598d31c53c8dc4a0ae2e4958eb6fbb37908c885a307c78187c",
    "qjs-darwin-x86_64": "fa2c5dc78095daff566b32fab995ced12927875253b84216b91b834af2ef2b74",
    "qjs-darwin-arm64": "91fe89916d3b0a6c01c4dc8382a99c3c1fd91ecfc214aa81ca051902bcce590d",
}

def fetch(url):
    request = urllib.request.Request(url, headers={"User-Agent": "PretinhoAudio-native-build"})
    with urllib.request.urlopen(request, timeout=180) as response:
        return response.read()

def save(name, data, expected=None):
    digest = hashlib.sha256(data).hexdigest()
    if expected and digest != expected:
        raise RuntimeError(f"SHA-256 inválido: {name}")
    target = BIN / name
    if target.exists() and hashlib.sha256(target.read_bytes()).hexdigest() == digest:
        return digest
    temporary = BIN / (name + ".new")
    temporary.write_bytes(data)
    temporary.chmod(0o755)
    temporary.replace(target)
    return digest

def main():
    system = platform.system().lower()
    arch = "arm64" if platform.machine().lower() in ("aarch64", "arm64") else "x64"
    if system not in ("windows", "linux", "darwin") or (system == "windows" and arch != "x64"):
        raise RuntimeError("Plataforma não suportada neste pacote.")
    BIN.mkdir(exist_ok=True)
    ext = ".exe" if system == "windows" else ""
    yt_name = "yt-dlp.exe" if system == "windows" else "yt-dlp_macos" if system == "darwin" else "yt-dlp_linux_aarch64" if arch == "arm64" else "yt-dlp_linux"
    base = f"https://github.com/yt-dlp/yt-dlp/releases/download/{YTDLP}/"
    sums = fetch(base + "SHA2-256SUMS").decode()
    expected = next(line.split()[0] for line in sums.splitlines() if line.split()[-1].lstrip("*") == yt_name)
    hashes = {"yt-dlp" + ext: save("yt-dlp" + ext, fetch(base + yt_name), expected)}
    qjs_name = f"qjs-{'windows' if system == 'windows' else system}-{'aarch64' if system == 'linux' and arch == 'arm64' else 'arm64' if arch == 'arm64' else 'x86_64'}{ext}"
    hashes["qjs" + ext] = save("qjs" + ext, fetch(f"https://github.com/quickjs-ng/quickjs/releases/download/{QJS}/{qjs_name}"), QJS_HASHES[qjs_name])
    ff_platform = "win32" if system == "windows" else system
    ff_base = "https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/"
    for tool in ("ffmpeg", "ffprobe"):
        target = BIN / (tool + ext)
        if not target.exists():
            hashes[tool + ext] = save(tool + ext, gzip.decompress(fetch(f"{ff_base}{tool}-{ff_platform}-{arch}.gz")))
        else:
            hashes[tool + ext] = hashlib.sha256(target.read_bytes()).hexdigest()
            target.chmod(0o755)
    (BIN / "yt-dlp-THIRD-PARTY-LICENSES.txt").write_bytes(fetch(f"https://raw.githubusercontent.com/yt-dlp/yt-dlp/{YTDLP}/THIRD_PARTY_LICENSES.txt"))
    (BIN / "QuickJS-LICENSE.txt").write_bytes(fetch(f"https://raw.githubusercontent.com/quickjs-ng/quickjs/{QJS}/LICENSE"))
    for suffix in ("LICENSE", "README"):
        (BIN / f"FFmpeg-BINARY.{suffix}").write_bytes(fetch(f"{ff_base}{ff_platform}-{arch}.{suffix}"))
    (BIN / "versions.json").write_text(json.dumps({"yt-dlp": YTDLP, "quickjs-ng": QJS, "ffmpegDistribution": "ffmpeg-static/b6.1.1", "sha256": hashes}, indent=2), encoding="utf-8")
    print("Ferramentas prontas. yt-dlp e QuickJS validados por SHA-256.")

if __name__ == "__main__":
    main()
