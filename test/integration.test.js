"use strict";
const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const http = require("node:http");
const { AudioEngine, run } = require("../src/core");
const root = path.resolve(__dirname, "..");
const exe = process.platform === "win32" ? ".exe" : "";
const tools = {
  ytdlp: path.join(root, "bin", "yt-dlp" + exe),
  ffmpeg: path.join(root, "bin", "ffmpeg" + exe),
  node: process.execPath,
};
function wait(engine, ids) {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      engine.close();
      reject(Error("Timeout na fila"));
    }, 120000);
    const check = () => {
      const jobs = engine.state.jobs.filter((j) => ids.includes(j.id));
      if (jobs.some((j) => j.status === "failed")) {
        done();
        reject(Error(jobs.find((j) => j.status === "failed").message));
      } else if (jobs.length && jobs.every((j) => j.status === "completed")) {
        done();
        resolve(jobs);
      }
    };
    const done = () => {
      clearTimeout(timer);
      engine.off("change", check);
    };
    engine.on("change", check);
    check();
  });
}
test(
  "FFmpeg e yt-dlp reais: conversão, download HTTP, tags, capa, colisão e restauração",
  { timeout: 180000 },
  async (t) => {
    const testRoot = path.join(root, ".test-data");
    fs.mkdirSync(testRoot, { recursive: true });
    const dir = fs.mkdtempSync(path.join(testRoot, "integration-"));
    const engine = new AudioEngine({
      dataDir: path.join(dir, "state"),
      outputDir: path.join(dir, "music"),
      tools,
    });
    t.after(() => {
      engine.close();
      if (!path.resolve(dir).startsWith(testRoot + path.sep))
        throw Error("Cleanup fora do escopo");
      fs.rmSync(dir, { recursive: true, force: true });
    });
    const wav = path.join(dir, "Tom de teste 440 Hz.wav");
    await run(tools.ffmpeg, [
      "-nostdin",
      "-hide_banner",
      "-loglevel",
      "error",
      "-f",
      "lavfi",
      "-i",
      "sine=frequency=440:duration=2",
      wav,
    ]);
    for (const format of [
      "mp3",
      "m4a",
      "aac",
      "opus",
      "ogg",
      "flac",
      "wav",
      "original",
    ]) {
      engine.configure({ format, cover: false });
      const { ids } = engine.addLocal([wav]);
      const promise = wait(engine, ids);
      engine.action("start", ids);
      const [job] = await promise;
      assert.ok(fs.statSync(job.outputPath).size > 100);
      const { stderr } = await run(tools.ffmpeg, [
        "-hide_banner",
        "-i",
        job.outputPath,
        "-f",
        "null",
        "-",
      ]);
      assert.match(stderr, /Audio:/);
      console.log("PASSOU conversão real", format);
    }
    const mp3 = engine.state.jobs.find((j) => j.options.format === "mp3");
    await engine.editTags(
      mp3.id,
      {
        title: "Teste integrado",
        artist: "Pretinho",
        album: "Validação",
        genre: "Test",
        date: "2026",
        track: "1",
      },
      path.join(root, "assets", "icon.png"),
    );
    const probe = await run(tools.ffmpeg, [
      "-hide_banner",
      "-i",
      mp3.outputPath,
      "-f",
      "null",
      "-",
    ]);
    assert.match(probe.stderr, /Teste integrado/);
    assert.match(probe.stderr, /Pretinho/);
    assert.match(probe.stderr, /attached pic/);
    assert.ok(
      fs
        .readdirSync(path.dirname(mp3.outputPath))
        .some((n) => n.includes(".before-tags-")),
    );
    const server = http.createServer((_req, res) => {
      res.writeHead(200, {
        "Content-Type": "audio/wav",
        "Content-Length": fs.statSync(wav).size,
      });
      fs.createReadStream(wav).pipe(res);
    });
    await new Promise((r) => server.listen(0, "127.0.0.1", r));
    t.after(() => server.close());
    engine.configure({ format: "mp3", cover: false });
    const inspected = await engine.inspect(
      `http://127.0.0.1:${server.address().port}/test.wav`,
    );
    assert.equal(inspected.entries.length, 1);
    const { ids } = engine.addInspection(inspected.id, [0]);
    const pending = wait(engine, ids);
    engine.action("start", ids);
    const [downloaded] = await pending;
    assert.ok(downloaded.outputPath.endsWith(".mp3"));
    assert.ok(fs.statSync(downloaded.outputPath).size > 100);
    assert.equal(downloaded.progress, 100);
    engine.action("remove", [downloaded.id]);
    const second = engine.addInspection(inspected.id, [0]);
    const pending2 = wait(engine, second.ids);
    engine.action("start", second.ids);
    const [dup] = await pending2;
    assert.notEqual(dup.outputPath, downloaded.outputPath);
    assert.ok(fs.existsSync(downloaded.outputPath));
    const restored = new AudioEngine({
      dataDir: engine.dataDir,
      outputDir: path.join(dir, "music"),
      tools,
    });
    assert.equal(restored.state.jobs.length, engine.state.jobs.length);
    restored.close();
  },
);

test(
  "pausa e retomada reais preservam .part e usam HTTP Range",
  { timeout: 120000 },
  async (t) => {
    const testRoot = path.join(root, ".test-data");
    fs.mkdirSync(testRoot, { recursive: true });
    const dir = fs.mkdtempSync(path.join(testRoot, "resume-"));
    const engine = new AudioEngine({
      dataDir: path.join(dir, "state"),
      outputDir: path.join(dir, "music"),
      tools,
    });
    const wav = path.join(dir, "long.wav");
    await run(tools.ffmpeg, [
      "-nostdin",
      "-loglevel",
      "error",
      "-f",
      "lavfi",
      "-i",
      "sine=frequency=330:duration=20",
      wav,
    ]);
    const data = fs.readFileSync(wav);
    let resumed = false;
    const requests = [];
    const server = http.createServer((req, res) => {
      requests.push({ method: req.method, range: req.headers.range });
      const start = Number(req.headers.range?.match(/bytes=(\d+)-/)?.[1] || 0);
      if (start > 0) resumed = true;
      res.writeHead(start ? 206 : 200, {
        "Content-Type": "audio/wav",
        "Accept-Ranges": "bytes",
        "Content-Length": data.length - start,
        ...(start
          ? {
              "Content-Range": `bytes ${start}-${data.length - 1}/${data.length}`,
            }
          : {}),
      });
      if (req.method === "HEAD") return res.end();
      let offset = start;
      const timer = setInterval(() => {
        const end = Math.min(data.length, offset + 8192);
        res.write(data.subarray(offset, end));
        offset = end;
        if (offset >= data.length) {
          clearInterval(timer);
          res.end();
        }
      }, 70);
      res.on("close", () => clearInterval(timer));
    });
    await new Promise((r) => server.listen(0, "127.0.0.1", r));
    t.after(() => {
      engine.close();
      server.close();
      if (!path.resolve(dir).startsWith(testRoot + path.sep))
        throw Error("Cleanup fora do escopo");
      fs.rmSync(dir, { recursive: true, force: true });
    });
    engine.configure({ cover: false });
    const r = await engine.inspect(
      `http://127.0.0.1:${server.address().port}/long.wav`,
    );
    const { ids } = engine.addInspection(r.id, [0]);
    await new Promise((resolve, reject) => {
      const timer = setTimeout(
        () => reject(Error("Não foi possível pausar o download")),
        25000,
      );
      const listener = (s) => {
        const j = s.jobs.find((j) => j.id === ids[0]);
        if (j.downloaded > 524288 && j.status === "downloading")
          engine.action("pause", ids);
        if (j.status === "paused" && !s.activeCount) {
          clearTimeout(timer);
          engine.off("change", listener);
          resolve();
        }
      };
      engine.on("change", listener);
      engine.action("start", ids);
    });
    assert.equal(engine.state.jobs[0].status, "paused");
    const cache = path.join(engine.dataDir, "jobs", ids[0]);
    assert.ok(fs.readdirSync(cache).some((n) => n.endsWith(".part")));
    const partial = fs.readdirSync(cache).find((n) => n.endsWith(".part"));
    const partialBytes = fs.statSync(path.join(cache, partial)).size;
    assert.ok(
      partialBytes > 0 && partialBytes < data.length,
      "O teste deve interromper antes de completar o arquivo.",
    );
    const done = wait(engine, ids);
    engine.action("start", ids);
    const [job] = await done;
    if (!resumed)
      console.log(
        "Diagnóstico de retomada:",
        JSON.stringify({ requests, logs: job.logs }),
      );
    assert.ok(resumed);
    assert.ok(fs.statSync(job.outputPath).size > 100);
  },
);
