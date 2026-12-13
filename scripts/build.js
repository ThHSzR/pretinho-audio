"use strict";
// Local tooling can use Electron's bundled Node without treating archive paths as mounted apps.
if (process.versions.electron) process.noAsar = true;
const { build, Platform, Arch } = require("electron-builder");
const path = require("node:path");
const fs = require("node:fs");
const root = path.resolve(__dirname, "..");
async function main() {
  const extension = process.platform === "win32" ? ".exe" : "";
  for (const file of ["yt-dlp", "ffmpeg", "ffprobe"])
    if (!fs.existsSync(path.join(root, "bin", file + extension)))
      throw Error("Execute npm run setup antes de empacotar.");
  const platform =
    process.platform === "win32"
      ? Platform.WINDOWS
      : process.platform === "darwin"
        ? Platform.MAC
        : Platform.LINUX;
  const arch = process.arch === "arm64" ? Arch.arm64 : Arch.x64;
  const targets = platform.createTarget(
    process.platform === "win32"
      ? ["nsis", "zip"]
      : process.platform === "darwin"
        ? ["dmg", "zip"]
        : ["AppImage", "deb"],
    arch,
  );
  const result = await build({
    targets,
    publish: "never",
    config: path.join(root, "electron-builder.yml"),
  });
  console.log(result.join("\n"));
}
main().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
