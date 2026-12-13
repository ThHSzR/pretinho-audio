"use strict";
const fs = require("node:fs");
const path = require("node:path");
const crypto = require("node:crypto");
const { gunzipSync } = require("node:zlib");
const root = path.resolve(__dirname, "..");
async function download(url) {
  const response = await fetch(url, { signal: AbortSignal.timeout(240000) });
  if (!response.ok) throw Error(`Falha HTTP ${response.status}: ${url}`);
  return Buffer.from(await response.arrayBuffer());
}
async function main() {
  const { platform, arch } = process;
  const supported = [
    "win32-x64",
    "darwin-x64",
    "darwin-arm64",
    "linux-x64",
    "linux-arm64",
  ];
  if (!supported.includes(`${platform}-${arch}`))
    throw Error("Plataforma não suportada neste pacote. Consulte o README.");
  fs.mkdirSync(path.join(root, "bin"), { recursive: true });
  const release = { tag_name: require("../tools.json").ytdlp };
  const binaryName =
    platform === "win32"
      ? "yt-dlp.exe"
      : platform === "darwin"
        ? "yt-dlp_macos"
        : arch === "arm64"
          ? "yt-dlp_linux_aarch64"
          : "yt-dlp_linux";
  const base = `https://github.com/yt-dlp/yt-dlp/releases/download/${release.tag_name}/`;
  console.log("Baixando yt-dlp", release.tag_name);
  const [binary, sums, license, ffmpegLicense, ffprobeGz] = await Promise.all([
    download(base + binaryName),
    download(base + "SHA2-256SUMS"),
    download(
      "https://raw.githubusercontent.com/yt-dlp/yt-dlp/" +
        release.tag_name +
        "/THIRD_PARTY_LICENSES.txt",
    ),
    download(
      "https://raw.githubusercontent.com/eugeneware/ffmpeg-static/master/LICENSE",
    ),
    download(
      `https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/ffprobe-${platform}-${arch}.gz`,
    ),
  ]);
  const line = sums
    .toString()
    .split("\n")
    .find(
      (l) => l.trim().split(/\s+/).at(-1).replace(/^\*/, "") === binaryName,
    );
  const expected = line?.trim().split(/\s+/)[0];
  const actual = crypto.createHash("sha256").update(binary).digest("hex");
  if (!expected || actual !== expected)
    throw Error("Checksum de yt-dlp não confere. Nada foi instalado.");
  const target = path.join(
    root,
    "bin",
    platform === "win32" ? "yt-dlp.exe" : "yt-dlp",
  );
  fs.writeFileSync(target, binary, { mode: 0o755 });
  fs.chmodSync(target, 0o755);
  fs.writeFileSync(
    path.join(root, "bin", "yt-dlp-THIRD-PARTY-LICENSES.txt"),
    license,
  );
  fs.writeFileSync(path.join(root, "bin", "FFmpeg-LICENSE.txt"), ffmpegLicense);
  const ffmpegSource = require("ffmpeg-static");
  const ffmpegTarget = path.join(
    root,
    "bin",
    platform === "win32" ? "ffmpeg.exe" : "ffmpeg",
  );
  fs.copyFileSync(ffmpegSource, ffmpegTarget);
  fs.chmodSync(ffmpegTarget, 0o755);
  const ffprobe = gunzipSync(ffprobeGz);
  const ffprobeTarget = path.join(
    root,
    "bin",
    platform === "win32" ? "ffprobe.exe" : "ffprobe",
  );
  fs.writeFileSync(ffprobeTarget, ffprobe, { mode: 0o755 });
  fs.chmodSync(ffprobeTarget, 0o755);
  for (const suffix of [".README", ".LICENSE"])
    if (fs.existsSync(ffmpegSource + suffix))
      fs.copyFileSync(
        ffmpegSource + suffix,
        path.join(root, "bin", "FFmpeg-BINARY" + suffix),
      );
  fs.writeFileSync(
    path.join(root, "bin", "versions.json"),
    JSON.stringify(
      {
        ytdlp: release.tag_name,
        sha256: actual,
        ffmpegStatic: require("ffmpeg-static/package.json").version,
        ffmpegSha256: crypto
          .createHash("sha256")
          .update(fs.readFileSync(ffmpegTarget))
          .digest("hex"),
        ffprobeSha256: crypto
          .createHash("sha256")
          .update(ffprobe)
          .digest("hex"),
        source: "https://github.com/eugeneware/ffmpeg-static",
        installedAt: new Date().toISOString(),
      },
      null,
      2,
    ),
  );
  console.log("Ferramentas prontas. yt-dlp validado por SHA-256.");
}
main().catch((e) => {
  console.error(e.message);
  process.exitCode = 1;
});
