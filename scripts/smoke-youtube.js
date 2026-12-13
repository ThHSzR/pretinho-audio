"use strict";
const { AudioEngine } = require("../src/core");
const path = require("node:path");
const fs = require("node:fs");
const root = path.resolve(__dirname, "..");
async function main() {
  const dir = path.join(root, ".test-data", "youtube-" + Date.now());
  const ext = process.platform === "win32" ? ".exe" : "";
  const engine = new AudioEngine({
    dataDir: path.join(dir, "state"),
    outputDir: path.join(dir, "music"),
    tools: {
      ytdlp: path.join(root, "bin", "yt-dlp" + ext),
      ffmpeg: path.join(root, "bin", "ffmpeg" + ext),
      node: require("electron"),
    },
  });
  // Public Blender Foundation film, identified by YouTube as Creative Commons Attribution.
  const found = await engine.inspect(
    "https://www.youtube.com/watch?v=aqz-KE-bpKQ",
  );
  const { ids } = engine.addInspection(found.id, [0]);
  await new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      engine.close();
      reject(Error("Tempo limite"));
    }, 180000);
    const listener = (s) => {
      const j = s.jobs.find((j) => j.id === ids[0]);
      if (j.status === "failed") {
        clearTimeout(timer);
        engine.off("change", listener);
        reject(Error(j.message));
      } else if (j.status === "completed") {
        clearTimeout(timer);
        engine.off("change", listener);
        console.log(
          JSON.stringify({
            status: j.status,
            title: j.title,
            bytes: fs.statSync(j.outputPath).size,
            format: j.options.format,
          }),
        );
        resolve();
      }
    };
    engine.on("change", listener);
    engine.action("start", ids);
  });
  engine.close();
}
main().catch((e) => {
  console.error(e.message);
  process.exitCode = 1;
});
