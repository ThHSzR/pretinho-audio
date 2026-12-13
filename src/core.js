"use strict";
const fs = require("node:fs");
const path = require("node:path");
const crypto = require("node:crypto");
const { spawn } = require("node:child_process");
const { EventEmitter } = require("node:events");

const FORMATS = ["mp3", "m4a", "aac", "opus", "ogg", "flac", "wav", "original"];
const ACTIVE = ["downloading", "converting"];
const LOCAL_EXT =
  /\.(mp3|mp4|m4a|aac|wav|flac|ogg|opus|webm|mkv|mov|wma|aiff|aif|m4v)$/i;
const DEFAULTS = {
  format: "mp3",
  bitrate: 320,
  concurrency: 1,
  retries: 3,
  speedLimit: 0,
  cover: true,
  playlistFolders: true,
  numbering: true,
  naming: "artist-title",
  autoStart: false,
  clipboard: false,
  notifications: true,
  closeToTray: true,
  subscriptionMinutes: 60,
  theme: "dark",
};
function httpUrl(value) {
  let u;
  try {
    u = new URL(String(value).trim());
  } catch {
    throw Error("Cole um endereço HTTP ou HTTPS válido.");
  }
  if (!["http:", "https:"].includes(u.protocol) || u.username || u.password)
    throw Error("O endereço deve usar HTTP/HTTPS, sem credenciais.");
  return u.href;
}
function safeName(value) {
  let s = String(value || "")
    .normalize("NFC")
    .replace(/[<>:"/\\|?*\x00-\x1f]/g, "_")
    .replace(/[. ]+$/g, "")
    .trim()
    .slice(0, 110);
  if (/^(con|prn|aux|nul|com[0-9]|lpt[0-9])(?:\.|$)/i.test(s)) s = "_" + s;
  return s || "Sem título";
}
function validateSettings(input, previous) {
  const s = { ...previous };
  for (const key of Object.keys(DEFAULTS))
    if (Object.hasOwn(input, key)) s[key] = input[key];
  if (Object.hasOwn(input, "outputDir")) {
    if (
      typeof input.outputDir !== "string" ||
      !path.isAbsolute(input.outputDir)
    )
      throw Error("Escolha uma pasta de destino absoluta.");
    s.outputDir = path.resolve(input.outputDir);
  }
  if (!FORMATS.includes(s.format)) throw Error("Formato inválido.");
  for (const [key, min, max] of [
    ["bitrate", 64, 320],
    ["concurrency", 1, 4],
    ["retries", 0, 10],
    ["speedLimit", 0, 102400],
    ["subscriptionMinutes", 15, 10080],
  ]) {
    if (!Number.isInteger(s[key]) || s[key] < min || s[key] > max)
      throw Error(`Valor inválido: ${key}.`);
  }
  for (const key of [
    "cover",
    "playlistFolders",
    "numbering",
    "autoStart",
    "clipboard",
    "notifications",
    "closeToTray",
  ])
    if (typeof s[key] !== "boolean") throw Error(`Opção inválida: ${key}.`);
  if (!["artist-title", "title", "index-title"].includes(s.naming))
    throw Error("Padrão de nome inválido.");
  if (!["dark", "light"].includes(s.theme)) throw Error("Tema inválido.");
  return s;
}
function redact(line) {
  return String(line)
    .replace(/https?:\/\/[^\s"']+/g, (value) => {
      try {
        const u = new URL(value);
        return (
          u.origin + u.pathname + (u.search ? "?[parâmetros omitidos]" : "")
        );
      } catch {
        return "[URL]";
      }
    })
    .slice(0, 1600);
}
class Store {
  constructor(dir, outputDir) {
    fs.mkdirSync(dir, { recursive: true });
    this.file = path.join(dir, "state.json");
    const empty = {
      schema: 1,
      settings: { ...DEFAULTS, outputDir },
      jobs: [],
      subscriptions: [],
    };
    this.state = empty;
    this.warning = "";
    if (fs.existsSync(this.file)) {
      try {
        this.state = this.read(this.file);
      } catch {
        // Keep the unreadable original available for recovery before writing anything.
        fs.copyFileSync(this.file, this.file + ".corrupt-" + Date.now());
        try {
          this.state = this.read(this.file + ".bak");
          this.warning =
            "Estado recuperado do backup. O arquivo danificado foi preservado.";
        } catch {
          throw Error(
            "O estado e seu backup não puderam ser lidos. Os arquivos foram preservados; restaure state.json antes de continuar.",
          );
        }
      }
    }
    this.state.settings = validateSettings(
      { ...DEFAULTS, ...this.state.settings },
      empty.settings,
    );
    for (const j of this.state.jobs)
      if (ACTIVE.includes(j.status) || j.status === "queued") {
        j.status = "paused";
        j.message =
          "Retome quando quiser. Seus arquivos parciais foram preservados.";
      }
    this.save();
  }
  read(file) {
    const s = JSON.parse(fs.readFileSync(file, "utf8"));
    if (
      s.schema !== 1 ||
      !Array.isArray(s.jobs) ||
      !Array.isArray(s.subscriptions) ||
      !s.settings
    )
      throw Error("Estado incompatível.");
    return s;
  }
  save() {
    const tmp = this.file + ".tmp";
    const fd = fs.openSync(tmp, "w", 0o600);
    try {
      fs.writeFileSync(fd, JSON.stringify(this.state, null, 2));
      fs.fsyncSync(fd);
    } finally {
      fs.closeSync(fd);
    }
    if (fs.existsSync(this.file)) {
      let valid = false;
      try {
        this.read(this.file);
        valid = true;
      } catch {}
      if (valid) fs.copyFileSync(this.file, this.file + ".bak");
    }
    fs.renameSync(tmp, this.file);
  }
}
function run(exe, args, { onLine, signal, timeout = 180000, env = {} } = {}) {
  return new Promise((resolve, reject) => {
    const child = spawn(exe, args, {
      windowsHide: true,
      shell: false,
      env: { ...process.env, ...env },
    });
    let stdout = "",
      stderr = "",
      settled = false,
      killed = false;
    const buffers = { out: "", err: "" };
    function terminate() {
      if (child.exitCode !== null || killed) return;
      killed = true;
      if (process.platform === "win32" && child.pid) {
        const killer = spawn(
          "taskkill",
          ["/pid", String(child.pid), "/T", "/F"],
          { windowsHide: true },
        );
        killer.on("error", () => child.kill());
      } else child.kill("SIGTERM");
    }
    const timer = setTimeout(() => {
      terminate();
    }, timeout);
    const abort = () => terminate();
    signal?.addEventListener("abort", abort, { once: true });
    if (signal?.aborted) terminate();
    function output(chunk, key) {
      const text = chunk.toString();
      if (key === "out") stdout += text;
      else stderr = (stderr + text).slice(-30000);
      if (stdout.length > 32 * 1024 * 1024) {
        terminate();
        return;
      }
      buffers[key] += text;
      const lines = buffers[key].split(/[\r\n]+/);
      buffers[key] = lines.pop();
      lines.forEach((line) => onLine?.(line));
    }
    child.stdout.setEncoding("utf8");
    child.stderr.setEncoding("utf8");
    child.stdout.on("data", (c) => output(c, "out"));
    child.stderr.on("data", (c) => output(c, "err"));
    const finish = (err, code) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      signal?.removeEventListener("abort", abort);
      for (const line of Object.values(buffers)) if (line) onLine?.(line);
      if (signal?.aborted) {
        const e = Error("Operação interrompida.");
        e.name = "AbortError";
        reject(e);
      } else if (err)
        reject(
          Error(
            `Não foi possível iniciar ${path.basename(exe)}: ${err.message}`,
          ),
        );
      else if (killed) reject(Error("Tempo limite excedido. Tente novamente."));
      else if (code !== 0)
        reject(
          Error(
            redact(
              stderr.trim().split("\n").slice(-5).join("\n") ||
                `Processo encerrado com código ${code}.`,
            ),
          ),
        );
      else resolve({ stdout, stderr });
    };
    child.on("error", (err) => finish(err));
    child.on("close", (code) => finish(null, code));
  });
}
function normalizeEntry(e, playlist, index) {
  let url = e.webpage_url || e.url;
  if (
    !url?.startsWith("http") &&
    e.id &&
    /youtube/i.test(e.ie_key || e.extractor || "")
  )
    url = `https://www.youtube.com/watch?v=${encodeURIComponent(e.id)}`;
  if (
    !url?.startsWith("http") ||
    ["[Private video]", "[Deleted video]"].includes(e.title)
  )
    return null;
  let artist = e.artist || e.creator || e.uploader || e.channel || "";
  let title = e.track || e.title || e.id;
  if (!e.track && !e.artist && title?.includes(" - ")) {
    const parts = title.split(" - ");
    artist = parts.shift();
    title = parts.join(" - ");
  }
  return {
    mediaId: String(e.id || url),
    url: httpUrl(url),
    title: String(title || "Sem título"),
    artist: String(artist),
    album: String(e.album || playlist || ""),
    playlist: String(playlist || ""),
    index: Number(e.playlist_index || index || 0),
    duration: Number(e.duration) || 0,
    thumbnail: /^https:\/\//.test(e.thumbnail || "")
      ? e.thumbnail
      : (e.thumbnails || []).find((t) => /^https:\/\//.test(t.url))?.url || "",
    source: String(e.extractor_key || e.ie_key || e.extractor || "Web"),
  };
}
function outputName(job, ext) {
  const s = job.options;
  const base =
    s.naming === "artist-title" && job.artist
      ? `${job.artist} - ${job.title}`
      : job.title;
  const prefix =
    (s.naming === "index-title" || (s.numbering && job.playlist)) && job.index
      ? String(job.index).padStart(3, "0") + " - "
      : "";
  return safeName(prefix + base) + "." + ext;
}
function uniqueCopy(source, dir, name) {
  fs.mkdirSync(dir, { recursive: true });
  const ext = path.extname(name),
    base = path.basename(name, ext);
  for (let n = 0; n < 10000; n++) {
    const target = path.join(dir, n ? `${base} (${n + 1})${ext}` : name);
    try {
      fs.copyFileSync(source, target, fs.constants.COPYFILE_EXCL);
      return target;
    } catch (e) {
      if (e.code !== "EEXIST") throw e;
    }
  }
  throw Error("Há arquivos demais com o mesmo nome no destino.");
}
class AudioEngine extends EventEmitter {
  constructor({ dataDir, outputDir, tools, runner = run }) {
    super();
    this.dataDir = dataDir;
    this.tools = tools;
    this.run = runner;
    this.store = new Store(dataDir, outputDir);
    this.state = this.store.state;
    this.active = new Map();
    this.inspections = new Map();
    this.closed = false;
    this.checking = false;
    this.lastProgress = 0;
  }
  snapshot() {
    return structuredClone({
      ...this.state,
      activeCount: this.active.size,
      warning: this.store.warning,
      checking: this.checking,
    });
  }
  change(persist = true) {
    if (persist) this.store.save();
    this.emit("change", this.snapshot());
  }
  configure(input) {
    this.state.settings = validateSettings(input, this.state.settings);
    this.change();
    this.pump();
    return this.snapshot();
  }
  baseArgs() {
    return [
      "--ignore-config",
      "--no-plugin-dirs",
      "--no-remote-components",
      "--no-js-runtimes",
      "--js-runtimes",
      `node:${this.tools.node || process.execPath}`,
      "--socket-timeout",
      "25",
      "--no-colors",
      "--encoding",
      "utf-8",
    ];
  }
  async inspect(raw, signal) {
    const url = httpUrl(raw);
    const { stdout } = await this.run(
      this.tools.ytdlp,
      [
        ...this.baseArgs(),
        "--dump-single-json",
        "--flat-playlist",
        "--playlist-end",
        "5000",
        "--skip-download",
        "--",
        url,
      ],
      { signal, env: { ELECTRON_RUN_AS_NODE: "1" } },
    );
    let data;
    try {
      data = JSON.parse(stdout);
    } catch {
      throw Error("A fonte não retornou metadados válidos.");
    }
    const playlist = Array.isArray(data.entries)
      ? data.title || "Playlist"
      : "";
    const entries = (data.entries || [data])
      .filter(Boolean)
      .map((e, i) => normalizeEntry(e, playlist, i + 1))
      .filter(Boolean);
    if (!entries.length)
      throw Error("Nenhuma faixa pública disponível nesse endereço.");
    const result = {
      id: crypto.randomUUID(),
      url,
      title: data.title || "Faixas encontradas",
      isPlaylist: !!playlist,
      entries,
      limit: 5000,
    };
    if (this.inspections.size >= 100)
      this.inspections.delete(this.inspections.keys().next().value);
    this.inspections.set(result.id, result);
    return result;
  }
  addInspection(inspectionId, indexes, overrides = {}) {
    const found = this.inspections.get(inspectionId);
    if (!found) throw Error("Essa análise expirou. Analise o link novamente.");
    if (!Array.isArray(indexes) || !indexes.length)
      throw Error("Selecione ao menos uma faixa.");
    const chosen = [...new Set(indexes)]
      .map((i) => found.entries[i])
      .filter(Boolean);
    return this.addEntries(chosen, overrides);
  }
  addEntries(entries, overrides = {}) {
    const settings = validateSettings(overrides, this.state.settings);
    const ids = [];
    let skipped = 0;
    for (const e of entries) {
      const key =
        (e.localPath ? path.resolve(e.localPath).toLowerCase() : e.url) +
        "|" +
        settings.format;
      if (
        this.state.jobs.some(
          (j) =>
            j.key === key &&
            (["queued", ...ACTIVE, "paused"].includes(j.status) ||
              (j.status === "completed" && fs.existsSync(j.outputPath || ""))),
        )
      ) {
        skipped++;
        continue;
      }
      const j = {
        ...e,
        id: crypto.randomUUID(),
        key,
        options: { ...settings },
        status: settings.autoStart ? "queued" : "paused",
        progress: 0,
        message: "Pronta para começar",
        createdAt: new Date().toISOString(),
        logs: [],
        tags: {},
        outputPath: "",
      };
      this.state.jobs.push(j);
      ids.push(j.id);
    }
    this.change();
    this.pump();
    return { ids, skipped };
  }
  addLocal(files) {
    const entries = files.map((file) => {
      if (
        !path.isAbsolute(file) ||
        !LOCAL_EXT.test(file) ||
        !fs.statSync(file).isFile()
      )
        throw Error("Arquivo de áudio/vídeo inválido.");
      return {
        localPath: file,
        title: path.basename(file, path.extname(file)),
        artist: "",
        album: "",
        duration: 0,
        playlist: "",
        index: 0,
        source: "Arquivo local",
        url: "",
        thumbnail: "",
      };
    });
    return this.addEntries(entries);
  }
  job(id) {
    const j = this.state.jobs.find((j) => j.id === id);
    if (!j) throw Error("Faixa não encontrada.");
    return j;
  }
  action(action, ids) {
    const selected = ids?.length
      ? ids.map((id) => this.job(id))
      : this.state.jobs;
    if (
      action === "remove" &&
      selected.some((j) => this.active.has(j.id) && j.status !== "completed")
    )
      throw Error("Pause as faixas em andamento antes de removê-las.");
    for (const j of selected) {
      if (
        action === "start" &&
        ["paused", "failed", "cancelled"].includes(j.status)
      ) {
        j.status = "queued";
        j.message = "Na fila";
      } else if (
        action === "pause" &&
        ["queued", ...ACTIVE].includes(j.status)
      ) {
        j.status = "paused";
        j.message = "Pausada";
        this.active.get(j.id)?.abort();
      } else if (
        action === "cancel" &&
        ["paused", "queued", ...ACTIVE, "failed"].includes(j.status)
      ) {
        j.status = "cancelled";
        j.message = "Cancelada";
        this.active.get(j.id)?.abort();
      } else if (action === "remove") {
        if (this.active.has(j.id) && j.status !== "completed")
          throw Error("Pause a faixa antes de removê-la.");
        this.state.jobs = this.state.jobs.filter((x) => x.id !== j.id); // Media and partial files are deliberately preserved.
      }
    }
    this.change();
    this.pump();
    return this.snapshot();
  }
  move(id, delta) {
    const i = this.state.jobs.findIndex((j) => j.id === id),
      n = Math.max(
        0,
        Math.min(this.state.jobs.length - 1, i + (delta > 0 ? 1 : -1)),
      );
    if (i < 0) throw Error("Faixa não encontrada.");
    const [j] = this.state.jobs.splice(i, 1);
    this.state.jobs.splice(n, 0, j);
    this.change();
  }
  log(job, line) {
    if (!line.trim() || line.startsWith("PA_")) return;
    job.logs.push(redact(line));
    if (job.logs.length > 100) job.logs.shift();
  }
  progress(job, line) {
    if (line.startsWith("PA_PROGRESS:")) {
      const [downloaded, total, estimate, speed, eta] = line
        .slice(12)
        .split("|")
        .map(Number);
      const size = total || estimate;
      job.progress = size
        ? Math.min(99, Math.max(0, (downloaded / size) * 100))
        : 0;
      job.speed = speed || 0;
      job.eta = eta || 0;
      job.downloaded = downloaded || 0;
      job.message = "Baixando áudio";
    } else if (
      /\[(ExtractAudio|Metadata|EmbedThumbnail|ThumbnailsConvertor|Fixup)/.test(
        line,
      ) ||
      line.startsWith("PA_POST:")
    ) {
      job.status = "converting";
      job.message = "Convertendo e organizando";
    } else this.log(job, line);
    if (Date.now() - this.lastProgress > 180) {
      this.lastProgress = Date.now();
      this.change(false);
    }
  }
  pump() {
    if (this.closed) return;
    while (this.active.size < this.state.settings.concurrency) {
      const j = this.state.jobs.find(
        (j) => j.status === "queued" && !this.active.has(j.id),
      );
      if (!j) break;
      const ctl = new AbortController();
      this.active.set(j.id, ctl);
      j.status = j.localPath ? "converting" : "downloading";
      j.message = "Preparando áudio";
      j.speed = 0;
      this.change();
      this.execute(j, ctl.signal)
        .catch((error) => {
          if (error.name !== "AbortError") {
            j.status = "failed";
            j.message = error.message;
            this.log(j, error.message);
          }
        })
        .finally(() => {
          this.active.delete(j.id);
          this.change();
          this.pump();
        });
    }
  }
  async execute(j, signal) {
    const dir = path.join(this.dataDir, "jobs", j.id);
    fs.mkdirSync(dir, { recursive: true });
    let source;
    if (j.localPath) {
      const format =
        j.options.format === "original"
          ? path.extname(j.localPath).slice(1).toLowerCase()
          : j.options.format;
      source = path.join(dir, "converted." + format);
      if (j.options.format === "original") fs.copyFileSync(j.localPath, source);
      else {
        const codecs = {
          mp3: "libmp3lame",
          m4a: "aac",
          aac: "aac",
          opus: "libopus",
          ogg: "libvorbis",
          flac: "flac",
          wav: "pcm_s16le",
        };
        const args = [
          "-nostdin",
          "-hide_banner",
          "-y",
          "-i",
          j.localPath,
          "-map",
          "0:a:0",
          "-vn",
          "-c:a",
          codecs[format],
        ];
        if (["mp3", "m4a", "aac", "opus"].includes(format))
          args.push(
            "-b:a",
            `${Math.min(j.options.bitrate, format === "opus" ? 256 : 320)}k`,
          );
        if (format === "ogg") args.push("-q:a", "6");
        args.push("-progress", "pipe:1", source);
        await this.run(this.tools.ffmpeg, args, {
          signal,
          timeout: 4 * 3600000,
          onLine: (line) => this.log(j, line),
        });
      }
    } else {
      const args = [
        ...this.baseArgs(),
        "--no-playlist",
        "--no-simulate",
        "--newline",
        "--progress",
        "--progress-delta",
        "0.3",
        "--continue",
        "--no-overwrites",
        "--concurrent-fragments",
        "1",
        "--retries",
        String(j.options.retries),
        "--fragment-retries",
        String(j.options.retries),
        "--retry-sleep",
        "exp=1:20",
        "-f",
        "bestaudio/best",
        "--ffmpeg-location",
        this.tools.ffmpeg,
        "-o",
        path.join(dir, "audio.%(ext)s"),
        "--extract-audio",
        "--audio-format",
        j.options.format === "original"
          ? "best"
          : j.options.format === "ogg"
            ? "vorbis"
            : j.options.format,
        "--audio-quality",
        `${j.options.bitrate}K`,
        "--embed-metadata",
        "--no-embed-info-json",
        "--progress-template",
        "download:PA_PROGRESS:%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s",
        "--progress-template",
        "postprocess:PA_POST:%(progress.status)s",
        "--print",
        "after_move:PA_FILE:%(filepath)j",
      ];
      if (j.options.speedLimit)
        args.push("--limit-rate", `${j.options.speedLimit}K`);
      if (
        j.options.cover &&
        ["mp3", "m4a", "opus", "ogg", "flac", "original"].includes(
          j.options.format,
        )
      )
        args.push("--embed-thumbnail", "--convert-thumbnails", "jpg");
      const { stdout } = await this.run(
        this.tools.ytdlp,
        [...args, "--", j.url],
        {
          signal,
          timeout: 4 * 3600000,
          env: { ELECTRON_RUN_AS_NODE: "1" },
          onLine: (line) => this.progress(j, line),
        },
      );
      const fileLine = stdout
        .split(/[\r\n]+/)
        .findLast((l) => l.startsWith("PA_FILE:"));
      if (!fileLine)
        throw Error("O download terminou sem informar um arquivo de áudio.");
      source = JSON.parse(fileLine.slice(8));
      if (path.dirname(path.resolve(source)) !== path.resolve(dir))
        throw Error("O conversor retornou um caminho inesperado.");
    }
    if (signal.aborted) {
      const e = Error("Pausado");
      e.name = "AbortError";
      throw e;
    }
    if (!fs.existsSync(source) || !fs.statSync(source).size)
      throw Error("O arquivo de saída está vazio ou ausente.");
    const tags = {
      title: j.title,
      artist: j.artist,
      album: j.album,
      track: j.index ? String(j.index) : "",
      ...j.tags,
    };
    source = await this.tagFile(source, tags, j.coverPath, signal);
    if (signal.aborted) {
      const e = Error("Pausado");
      e.name = "AbortError";
      throw e;
    }
    const destination =
      j.options.playlistFolders && j.playlist
        ? path.join(j.options.outputDir, safeName(j.playlist))
        : j.options.outputDir;
    j.outputPath = uniqueCopy(
      source,
      destination,
      outputName(j, path.extname(source).slice(1)),
    );
    j.bytes = fs.statSync(j.outputPath).size;
    j.status = "completed";
    j.progress = 100;
    j.message = "Pronta para ouvir";
    j.completedAt = new Date().toISOString();
    j.speed = 0;
    j.eta = 0;
    // Only files generated inside this job's cache are eligible for cleanup.
    fs.rmSync(dir, { recursive: true, force: true });
    this.change();
    this.emit("completed", structuredClone(j));
  }
  async tagFile(source, tags, cover, signal) {
    const ext = path.extname(source).toLowerCase();
    const target = path.join(path.dirname(source), crypto.randomUUID() + ext);
    const hasCover = cover && [".mp3", ".m4a", ".flac"].includes(ext);
    if (cover && !hasCover)
      throw Error("Capa personalizada disponível para MP3, M4A e FLAC.");
    const args = [
      "-nostdin",
      "-hide_banner",
      "-loglevel",
      "error",
      "-y",
      "-i",
      source,
    ];
    if (hasCover) args.push("-i", cover);
    args.push("-map", "0:a:0");
    if (hasCover)
      args.push(
        "-map",
        "1:v:0",
        "-c:v",
        "mjpeg",
        "-disposition:v:0",
        "attached_pic",
      );
    else if ([".mp3", ".m4a", ".flac"].includes(ext)) args.push("-map", "0:v?");
    args.push("-c:a", "copy");
    if (!hasCover && [".mp3", ".m4a", ".flac"].includes(ext))
      args.push("-c:v", "copy");
    for (const key of ["title", "artist", "album", "genre", "date", "track"])
      if (tags[key] !== undefined)
        args.push("-metadata", `${key}=${String(tags[key]).slice(0, 1000)}`);
    if (ext === ".mp3") args.push("-id3v2_version", "3");
    args.push(target);
    try {
      await this.run(this.tools.ffmpeg, args, { signal, timeout: 300000 });
      return target;
    } catch (e) {
      if (fs.existsSync(target)) fs.unlinkSync(target);
      throw e;
    }
  }
  async editTags(id, tags, coverPath) {
    const j = this.job(id);
    if (this.active.has(id)) throw Error("Pause a faixa antes de editar.");
    const clean = {};
    for (const k of ["title", "artist", "album", "genre", "date", "track"])
      if (typeof tags[k] === "string") clean[k] = tags[k].slice(0, 1000);
    if (j.status === "completed") {
      if (!fs.existsSync(j.outputPath))
        throw Error("O arquivo foi movido ou removido.");
      const temp = await this.tagFile(j.outputPath, clean, coverPath);
      const backup = j.outputPath + ".before-tags-" + Date.now() + ".bak";
      fs.copyFileSync(j.outputPath, backup, fs.constants.COPYFILE_EXCL);
      try {
        fs.renameSync(temp, j.outputPath);
      } catch (e) {
        if (fs.existsSync(temp)) fs.unlinkSync(temp);
        throw e;
      }
    }
    j.tags = { ...j.tags, ...clean };
    for (const k of ["title", "artist", "album"])
      if (Object.hasOwn(clean, k)) j[k] = clean[k];
    if (coverPath) j.coverPath = coverPath;
    this.change();
    return this.snapshot();
  }
  subscribe(inspectionId) {
    const found = this.inspections.get(inspectionId);
    if (!found?.isPlaylist)
      throw Error("Analise uma playlist ou canal primeiro.");
    if (this.state.subscriptions.some((s) => s.url === found.url))
      throw Error("Essa fonte já está sendo acompanhada.");
    const sub = {
      id: crypto.randomUUID(),
      url: found.url,
      title: found.title,
      enabled: true,
      seen: found.entries.map((e) => e.url),
      checkedAt: new Date().toISOString(),
      error: "",
      nextAt: new Date().toISOString(),
    };
    this.state.subscriptions.push(sub);
    this.change();
    return sub;
  }
  subscriptionAction(id, action) {
    const s = this.state.subscriptions.find((s) => s.id === id);
    if (!s) throw Error("Assinatura não encontrada.");
    if (action === "remove")
      this.state.subscriptions = this.state.subscriptions.filter(
        (s) => s.id !== id,
      );
    else if (action === "toggle") s.enabled = !s.enabled;
    else if (action === "check") s.nextAt = new Date().toISOString();
    this.change();
  }
  async checkSubscriptions() {
    if (this.checking || this.closed) return;
    if (
      !this.state.subscriptions.some(
        (s) =>
          s.enabled &&
          (!s.nextAt || new Date(s.nextAt).getTime() <= Date.now()),
      )
    )
      return;
    this.checking = true;
    this.change(false);
    try {
      for (const sub of [...this.state.subscriptions]) {
        if (this.closed) break;
        if (!sub.enabled || new Date(sub.nextAt).getTime() > Date.now())
          continue;
        try {
          this.subscriptionController = new AbortController();
          const found = await this.inspect(
            sub.url,
            this.subscriptionController.signal,
          );
          if (!this.state.subscriptions.includes(sub)) continue;
          const fresh = found.entries.filter((e) => !sub.seen.includes(e.url));
          this.addEntries(fresh);
          sub.seen = [
            ...new Set([...sub.seen, ...found.entries.map((e) => e.url)]),
          ];
          sub.error = "";
          sub.checkedAt = new Date().toISOString();
        } catch (e) {
          if (this.closed) break;
          sub.error = e.message;
        }
        sub.nextAt = new Date(
          Date.now() +
            (sub.error
              ? Math.max(15, this.state.settings.subscriptionMinutes)
              : this.state.settings.subscriptionMinutes) *
              60000,
        ).toISOString();
        this.change();
      }
    } finally {
      this.checking = false;
      this.change(false);
    }
  }
  async diagnostics() {
    const checks = await Promise.allSettled([
      this.run(this.tools.ytdlp, ["--version"]),
      this.run(this.tools.ffmpeg, ["-version"]),
    ]);
    return checks.map((r, i) => ({
      name: i ? "FFmpeg" : "yt-dlp",
      ok: r.status === "fulfilled",
      version:
        r.status === "fulfilled"
          ? r.value.stdout.split("\n")[0].trim()
          : r.reason.message,
    }));
  }
  close() {
    this.closed = true;
    this.subscriptionController?.abort();
    this.action("pause");
  }
}
module.exports = {
  AudioEngine,
  Store,
  run,
  httpUrl,
  safeName,
  validateSettings,
  normalizeEntry,
  uniqueCopy,
  outputName,
  FORMATS,
  DEFAULTS,
  LOCAL_EXT,
};
