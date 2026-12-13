"use strict";
const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const crypto = require("node:crypto");
const {
  AudioEngine,
  Store,
  safeName,
  httpUrl,
  validateSettings,
  uniqueCopy,
  normalizeEntry,
  DEFAULTS,
} = require("../src/core");
const root = path.resolve(__dirname, "..", ".test-data");
fs.mkdirSync(root, { recursive: true });
function fixture(t, runner) {
  const dir = fs.mkdtempSync(path.join(root, "unit-"));
  const e = new AudioEngine({
    dataDir: path.join(dir, "state"),
    outputDir: path.join(dir, "music"),
    tools: { ytdlp: "ytdlp", ffmpeg: "ffmpeg", node: "node" },
    runner,
  });
  t.after(() => {
    e.close();
    if (!path.resolve(dir).startsWith(root + path.sep))
      throw Error("Cleanup fora do escopo");
    fs.rmSync(dir, { recursive: true, force: true });
  });
  return { e, dir };
}
const entry = (url) => ({
  title: "Teste",
  artist: "Artista",
  album: "",
  url: url || "https://example.com/test",
  playlist: "",
  index: 1,
  duration: 10,
  source: "Test",
  thumbnail: "",
});
test("URLs: rejeita protocolos locais, credenciais e opções de CLI", () => {
  for (const s of [
    "file:///C:/secret.mp3",
    "--exec calc",
    "https://u:p@example.com/a",
    "javascript:alert(1)",
  ])
    assert.throws(() => httpUrl(s));
  assert.equal(
    httpUrl("https://example.com/a?x=1"),
    "https://example.com/a?x=1",
  );
});
test("nomes: protege caminhos, reservados e ponto final no Windows", () => {
  assert.equal(safeName("../a/b:c*?"), ".._a_b_c__");
  assert.equal(safeName("CON"), "_CON");
  assert.equal(safeName("abc. "), "abc");
  assert.equal(safeName(""), "Sem título");
});
test("preferências: rejeita limites e mantém apenas campos previstos", () => {
  for (const data of [
    { concurrency: 20 },
    { retries: -1 },
    { format: "exe" },
    { clipboard: "true" },
    { theme: "x" },
  ])
    assert.throws(() => validateSettings(data, DEFAULTS));
  assert.equal(
    validateSettings({ arbitrary: "no", bitrate: 192 }, DEFAULTS).arbitrary,
    undefined,
  );
});
test("escrita no destino nunca sobrescreve arquivo existente", (t) => {
  const { dir } = fixture(t);
  const source = path.join(dir, "source");
  fs.writeFileSync(source, "novo");
  const dest = path.join(dir, "out");
  fs.mkdirSync(dest);
  fs.writeFileSync(path.join(dest, "a.mp3"), "original");
  const result = uniqueCopy(source, dest, "a.mp3");
  assert.equal(path.basename(result), "a (2).mp3");
  assert.equal(fs.readFileSync(path.join(dest, "a.mp3"), "utf8"), "original");
});
test("reinício: fila e operações em curso voltam pausadas", (t) => {
  const { e, dir } = fixture(t);
  e.addEntries([entry()]);
  e.state.jobs[0].status = "downloading";
  e.store.save();
  const s = new Store(path.join(dir, "state"), path.join(dir, "music"));
  assert.equal(s.state.jobs[0].status, "paused");
});
test("recuperação: backup válido e cópia do estado corrompido", (t) => {
  const { e, dir } = fixture(t);
  e.addEntries([entry()]);
  e.store.save();
  fs.writeFileSync(e.store.file, "{bad");
  const recovered = new Store(path.join(dir, "state"), path.join(dir, "music"));
  assert.equal(recovered.state.jobs.length, 1);
  assert.match(recovered.warning, /backup/);
  assert.ok(
    fs
      .readdirSync(path.join(dir, "state"))
      .some((n) => n.includes(".corrupt-")),
  );
});
test("normalização de playlist preserva índice e separa artista/título", () => {
  const e = normalizeEntry(
    { id: "abc", ie_key: "Youtube", title: "Artista - Música" },
    "Disco",
    7,
  );
  assert.equal(e.url, "https://www.youtube.com/watch?v=abc");
  assert.equal(e.title, "Música");
  assert.equal(e.artist, "Artista");
  assert.equal(e.index, 7);
  assert.equal(
    normalizeEntry(
      { title: "[Private video]", url: "https://example.com/" },
      "",
      0,
    ),
    null,
  );
});
test("inspeção usa argumentos isolados e seleção ignora duplicadas", async (t) => {
  let args;
  const { e } = fixture(t, async (_exe, a) => {
    args = a;
    return {
      stdout: JSON.stringify({
        title: "Lista",
        entries: [
          { id: "1", url: "https://example.com/1", title: "Um" },
          { id: "2", url: "https://example.com/2", title: "Dois" },
        ],
      }),
    };
  });
  const r = await e.inspect("https://example.com/list?x=1&exec=bad");
  assert.equal(args.at(-2), "--");
  assert.equal(r.entries.length, 2);
  assert.equal(e.addInspection(r.id, [1]).ids.length, 1);
  assert.equal(e.state.jobs[0].title, "Dois");
  assert.equal(e.addInspection(r.id, [1]).skipped, 1);
});
test("deduplicação permite recompor arquivos concluídos ausentes", (t) => {
  const { e, dir } = fixture(t);
  e.addEntries([entry()]);
  const j = e.state.jobs[0];
  j.status = "completed";
  j.outputPath = path.join(dir, "missing.mp3");
  assert.equal(e.addEntries([entry()]).ids.length, 1);
});
test("erro da ferramenta aparece na fila e não conclui sem arquivo", async (t) => {
  const { e } = fixture(t, async () => {
    throw Error("HTTP 403");
  });
  e.addEntries([entry()]);
  await new Promise((resolve) => {
    e.on("change", (s) => {
      if (s.jobs[0].status === "failed") resolve();
    });
    e.action("start");
  });
  assert.equal(e.state.jobs[0].status, "failed");
  assert.match(e.state.jobs[0].message, /403/);
});
test("pausa cancela o processo, preserva estado e permite retomada", async (t) => {
  let aborted = false;
  const { e } = fixture(
    t,
    (_exe, _args, { signal }) =>
      new Promise((_res, reject) =>
        signal.addEventListener("abort", () => {
          aborted = true;
          const err = Error("abort");
          err.name = "AbortError";
          reject(err);
        }),
      ),
  );
  e.addEntries([entry()]);
  e.action("start");
  assert.equal(e.active.size, 1);
  e.action("pause");
  await new Promise((r) => setImmediate(r));
  assert.equal(aborted, true);
  assert.equal(e.state.jobs[0].status, "paused");
  assert.equal(e.active.size, 0);
});
test("assinatura: adiciona só novidades, registra falha e recupera", async (t) => {
  let fail = false,
    count = 1;
  const { e } = fixture(t, async () => {
    if (fail) throw Error("Rede indisponível");
    return {
      stdout: JSON.stringify({
        title: "Canal",
        entries: Array.from({ length: count }, (_, i) => ({
          id: String(i),
          title: "Faixa " + i,
          url: "https://example.com/" + i,
        })),
      }),
    };
  });
  const r = await e.inspect("https://example.com/channel");
  e.addInspection(r.id, [0]);
  const s = e.subscribe(r.id);
  await e.checkSubscriptions();
  assert.equal(e.state.jobs.length, 1);
  count = 2;
  s.nextAt = "";
  await e.checkSubscriptions();
  assert.equal(e.state.jobs.length, 2);
  assert.equal(s.seen.length, 2);
  fail = true;
  s.nextAt = "";
  await e.checkSubscriptions();
  assert.match(s.error, /Rede/);
  fail = false;
  s.nextAt = "";
  await e.checkSubscriptions();
  assert.equal(s.error, "");
  assert.equal(e.state.jobs.length, 2);
});
test("remoção de histórico preserva músicas e parciais", (t) => {
  const { e, dir } = fixture(t);
  e.addEntries([entry()]);
  const j = e.state.jobs[0];
  j.outputPath = path.join(dir, "keep.mp3");
  fs.writeFileSync(j.outputPath, "audio");
  const cache = path.join(e.dataDir, "jobs", j.id);
  fs.mkdirSync(cache, { recursive: true });
  fs.writeFileSync(path.join(cache, "audio.part"), "parcial");
  e.action("remove", [j.id]);
  assert.ok(fs.existsSync(j.outputPath));
  assert.ok(fs.existsSync(path.join(cache, "audio.part")));
});
