"use strict";
const {
  app,
  BrowserWindow,
  ipcMain,
  dialog,
  shell,
  clipboard,
  Notification,
  Tray,
  Menu,
  nativeImage,
  protocol,
  net,
} = require("electron");
const path = require("node:path");
const fs = require("node:fs");
const { pathToFileURL } = require("node:url");
const { AudioEngine, httpUrl } = require("./core");

protocol.registerSchemesAsPrivileged([
  {
    scheme: "pretinho",
    privileges: {
      standard: true,
      secure: true,
      supportFetchAPI: true,
      stream: true,
    },
  },
]);
if (process.env.PRETINHO_DATA_DIR)
  app.setPath("userData", path.resolve(process.env.PRETINHO_DATA_DIR));
if (!app.requestSingleInstanceLock()) app.quit();
let win,
  tray,
  engine,
  quitting = false,
  lastClipboard = "",
  lastClipboardLink = "",
  inspectController;
const coverPaths = new Set();
const uiRoot = path.join(__dirname, "ui");
function icon() {
  return nativeImage.createFromPath(
    path.join(__dirname, "..", "assets", "icon.png"),
  );
}
function show() {
  if (win) {
    win.show();
    win.focus();
  }
}
function createWindow() {
  win = new BrowserWindow({
    width: 1320,
    height: 860,
    minWidth: 920,
    minHeight: 650,
    title: "Pretinho Audio",
    backgroundColor: "#101215",
    icon: icon(),
    autoHideMenuBar: true,
    webPreferences: {
      preload: path.join(__dirname, "preload.js"),
      nodeIntegration: false,
      contextIsolation: true,
      sandbox: true,
      webSecurity: true,
    },
  });
  win.loadURL("pretinho://app/index.html");
  win.webContents.setWindowOpenHandler(() => ({ action: "deny" }));
  win.webContents.on("will-navigate", (e) => e.preventDefault());
  win.webContents.session.setPermissionRequestHandler((_wc, _p, cb) =>
    cb(false),
  );
  win.on("close", (e) => {
    if (!quitting && tray && engine.state.settings.closeToTray) {
      e.preventDefault();
      win.hide();
    }
  });
  win.on("closed", () => {
    win = null;
  });
}
function send(channel, data) {
  if (win && !win.isDestroyed()) win.webContents.send(channel, data);
}
function register(name, handler) {
  ipcMain.handle(name, async (event, ...args) => {
    if (
      !event.senderFrame ||
      event.senderFrame.url !== "pretinho://app/index.html" ||
      event.sender !== win?.webContents
    )
      throw Error("Origem não autorizada.");
    try {
      return { ok: true, value: await handler(...args) };
    } catch (error) {
      return { ok: false, error: error.message };
    }
  });
}
function csvCell(value) {
  let s = String(value ?? "");
  if (/^[=+@\-\t\r]/.test(s)) s = "'" + s;
  return '"' + s.replaceAll('"', '""') + '"';
}
app
  .whenReady()
  .then(async () => {
    if (process.platform === "win32")
      app.setAppUserModelId("br.eng.thsouza.pretinhoaudio");
    protocol.handle("pretinho", (request) => {
      const u = new URL(request.url);
      if (u.hostname !== "app")
        return new Response("Não encontrado", { status: 404 });
      if (u.pathname === "/media") {
        const j = engine?.state.jobs.find(
          (x) => x.id === u.searchParams.get("id") && x.status === "completed",
        );
        if (!j?.outputPath || !fs.existsSync(j.outputPath))
          return new Response("Arquivo ausente", { status: 404 });
        return net.fetch(pathToFileURL(j.outputPath).href, {
          headers: request.headers,
        });
      }
      const target = path.resolve(uiRoot, "." + decodeURIComponent(u.pathname));
      if (!target.startsWith(uiRoot + path.sep) || !fs.existsSync(target))
        return new Response("Não encontrado", { status: 404 });
      return net.fetch(pathToFileURL(target).href);
    });
    const toolRoot = app.isPackaged
      ? path.join(process.resourcesPath, "bin")
      : path.join(__dirname, "..", "bin");
    engine = new AudioEngine({
      dataDir: app.getPath("userData"),
      outputDir:
        process.env.PRETINHO_OUTPUT_DIR ||
        path.join(app.getPath("music"), "Pretinho Audio"),
      tools: {
        ytdlp: path.join(
          toolRoot,
          process.platform === "win32" ? "yt-dlp.exe" : "yt-dlp",
        ),
        ffmpeg: path.join(
          toolRoot,
          process.platform === "win32" ? "ffmpeg.exe" : "ffmpeg",
        ),
        node: process.execPath,
      },
    });
    engine.on("change", (state) => {
      send("state", state);
      if (win) {
        const running = state.jobs.filter((j) =>
          ["downloading", "converting"].includes(j.status),
        );
        win.setProgressBar(
          running.length
            ? running.reduce((n, j) => n + j.progress, 0) / running.length / 100
            : -1,
        );
      }
    });
    engine.on("completed", (job) => {
      if (engine.state.settings.notifications && Notification.isSupported())
        new Notification({
          title: "Áudio pronto",
          body: job.title,
          icon: icon(),
        }).show();
    });
    register("state:get", () => engine.snapshot());
    register("onboarding:finish", async () => {
      const outputDir = engine.state.settings.outputDir;
      fs.mkdirSync(outputDir, { recursive: true });
      fs.accessSync(outputDir, fs.constants.W_OK);
      engine.state.onboarded = true;
      engine.change();
      return engine.snapshot();
    });
    register("clipboard:read", () => clipboard.readText());
    register("inspect", async (raw) => {
      inspectController?.abort();
      inspectController = new AbortController();
      return engine.inspect(raw, inspectController.signal);
    });
    register("inspect:cancel", () => inspectController?.abort());
    register("queue:add", (id, indexes, opts) =>
      engine.addInspection(id, indexes, opts),
    );
    register("queue:action", (action, ids) => {
      if (
        !["start", "pause", "cancel", "remove"].includes(action) ||
        (ids && (!Array.isArray(ids) || ids.length > 10000))
      )
        throw Error("Ação inválida.");
      return engine.action(action, ids);
    });
    register("queue:move", (id, delta) => engine.move(id, delta));
    register("files:pick", async () => {
      const result = await dialog.showOpenDialog(win, {
        properties: ["openFile", "multiSelections"],
        filters: [
          {
            name: "Áudio e vídeo",
            extensions: [
              "mp3",
              "mp4",
              "m4a",
              "aac",
              "wav",
              "flac",
              "ogg",
              "opus",
              "webm",
              "mkv",
              "mov",
              "wma",
              "aiff",
              "aif",
              "m4v",
            ],
          },
        ],
      });
      if (!result.canceled) return engine.addLocal(result.filePaths);
    });
    register("folder:pick", async () => {
      const r = await dialog.showOpenDialog(win, {
        defaultPath: engine.state.settings.outputDir,
        properties: ["openDirectory", "createDirectory"],
      });
      return r.canceled ? null : r.filePaths[0];
    });
    register("files:drop", (files) => {
      if (
        !Array.isArray(files) ||
        files.length > 1000 ||
        files.some((f) => typeof f !== "string")
      )
        throw Error("Seleção de arquivos inválida.");
      return engine.addLocal(files);
    });
    register("settings:save", (input) => engine.configure(input));
    register("file:reveal", (id) => {
      const j = engine.job(id);
      if (!j.outputPath || !fs.existsSync(j.outputPath))
        throw Error("O arquivo não está mais no destino.");
      shell.showItemInFolder(j.outputPath);
    });
    register("folder:open", async () => {
      const p = engine.state.settings.outputDir;
      fs.mkdirSync(p, { recursive: true });
      const error = await shell.openPath(p);
      if (error) throw Error(error);
    });
    register("source:open", (id) =>
      shell.openExternal(httpUrl(engine.job(id).url)),
    );
    register("cover:pick", async () => {
      const r = await dialog.showOpenDialog(win, {
        properties: ["openFile"],
        filters: [{ name: "Capa", extensions: ["jpg", "jpeg", "png"] }],
      });
      if (r.canceled) return null;
      const file = r.filePaths[0];
      if (fs.statSync(file).size > 20 * 1024 * 1024)
        throw Error("Use uma capa de até 20 MB.");
      const dir = path.join(app.getPath("userData"), "covers");
      fs.mkdirSync(dir, { recursive: true });
      const target = path.join(
        dir,
        require("node:crypto").randomUUID() + path.extname(file),
      );
      fs.copyFileSync(file, target);
      coverPaths.add(target);
      return target;
    });
    register("tags:save", (id, tags, cover) => {
      if (cover && !coverPaths.has(cover))
        throw Error("Selecione a capa novamente.");
      return engine.editTags(id, tags, cover);
    });
    register("subscription:add", (id) => engine.subscribe(id));
    register("subscription:action", async (id, action) => {
      if (!["remove", "toggle", "check"].includes(action))
        throw Error("Ação inválida.");
      engine.subscriptionAction(id, action);
      if (action === "check") await engine.checkSubscriptions();
    });
    register("export", async (type, ids) => {
      if (!["csv", "m3u"].includes(type)) throw Error("Formato inválido.");
      const jobs = engine.state.jobs.filter(
        (j) =>
          (!ids?.length || ids.includes(j.id)) &&
          (type === "csv" || j.status === "completed"),
      );
      if (!jobs.length) throw Error("Nenhuma faixa disponível para exportar.");
      const r = await dialog.showSaveDialog(win, {
        defaultPath: `Pretinho Audio.${type === "m3u" ? "m3u8" : "csv"}`,
        filters: [
          {
            name: type.toUpperCase(),
            extensions: [type === "m3u" ? "m3u8" : "csv"],
          },
        ],
      });
      if (r.canceled) return;
      const text =
        type === "m3u"
          ? "#EXTM3U\n" +
            jobs
              .map(
                (j) =>
                  `#EXTINF:${Math.round(j.duration || -1)},${(j.artist + " - " + j.title).replace(/[\r\n]/g, " ")}\n${j.outputPath}`,
              )
              .join("\n") +
            "\n"
          : "\uFEFF" +
            [
              ["Título", "Artista", "Álbum", "URL", "Estado", "Arquivo"],
              ...jobs.map((j) => [
                j.title,
                j.artist,
                j.album,
                j.url,
                j.status,
                j.outputPath,
              ]),
            ]
              .map((row) => row.map(csvCell).join(";"))
              .join("\r\n");
      fs.writeFileSync(r.filePath, text, "utf8");
      return r.filePath;
    });
    register("links:import", async () => {
      const r = await dialog.showOpenDialog(win, {
        properties: ["openFile"],
        filters: [{ name: "Lista de links", extensions: ["txt", "csv"] }],
      });
      if (r.canceled) return "";
      if (fs.statSync(r.filePaths[0]).size > 2 * 1024 * 1024)
        throw Error("Use uma lista com até 2 MB.");
      return (
        fs
          .readFileSync(r.filePaths[0], "utf8")
          .match(/https?:\/\/[^\s<>";]+/g) || []
      ).join("\n");
    });
    register("diagnostics", async () => ({
      tools: await engine.diagnostics(),
      app: app.getVersion(),
      electron: process.versions.electron,
      dataDir: app.getPath("userData"),
      platform: `${process.platform} ${process.arch}`,
    }));
    register("app:quit", () => {
      quitting = true;
      app.quit();
    });
    createWindow();
    tray = new Tray(icon());
    tray.setToolTip("Pretinho Audio");
    tray.on("double-click", show);
    tray.setContextMenu(
      Menu.buildFromTemplate([
        { label: "Abrir Pretinho Audio", click: show },
        { label: "Iniciar fila", click: () => engine.action("start") },
        { label: "Pausar fila", click: () => engine.action("pause") },
        { type: "separator" },
        {
          label: "Sair",
          click: () => {
            quitting = true;
            app.quit();
          },
        },
      ]),
    );
    const timer = setInterval(() => {
      engine.checkSubscriptions().catch((e) => send("notice", e.message));
      if (!engine.state.settings.clipboard) return;
      const value = clipboard.readText().trim();
      if (value === lastClipboard) return;
      lastClipboard = value;
      try {
        const u = new URL(value);
        if (
          /^(www\.|music\.|m\.)?(youtube\.com|youtu\.be|soundcloud\.com|bandcamp\.com|vimeo\.com)$/.test(
            u.hostname,
          ) &&
          ["http:", "https:"].includes(u.protocol) &&
          value !== lastClipboardLink
        ) {
          lastClipboardLink = value;
          send("clipboard:link", value);
          show();
        }
      } catch {}
    }, 2000);
    timer.unref();
  })
  .catch((error) => {
    dialog.showErrorBox("Não foi possível iniciar", error.message);
    app.quit();
  });
app.on("second-instance", show);
app.on("before-quit", () => {
  quitting = true;
  inspectController?.abort();
  engine?.close();
});
app.on("window-all-closed", () => {
  if (!tray) app.quit();
});
