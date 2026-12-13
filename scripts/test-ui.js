"use strict";
const { _electron: electron } = require("playwright-core");
const assert = require("node:assert/strict");
const path = require("node:path");
const fs = require("node:fs");
const root = path.resolve(__dirname, "..");
async function main() {
  const dir = path.join(root, ".test-data", "ui-" + Date.now());
  fs.mkdirSync(dir, { recursive: true });
  const errors = [];
  const executablePath = process.env.PRETINHO_TEST_EXECUTABLE;
  const instance = await electron.launch({
    executablePath,
    args: [
      ...(executablePath ? [] : [root]),
      ...(process.platform === "linux"
        ? ["--disable-gpu", "--ozone-platform=x11"]
        : []),
    ],
    env: {
      ...process.env,
      ELECTRON_RUN_AS_NODE: undefined,
      PRETINHO_DATA_DIR: dir,
      PRETINHO_OUTPUT_DIR: path.join(dir, "music"),
    },
  });
  try {
    const page = await instance.firstWindow();
    await instance.evaluate(({ BrowserWindow }) => {
      const window = BrowserWindow.getAllWindows()[0];
      window.show();
      window.focus();
    });
    await page.evaluate(
      () =>
        new Promise((resolve) =>
          requestAnimationFrame(() => requestAnimationFrame(resolve)),
        ),
    );
    page.on("pageerror", (e) => errors.push(e.message));
    page.on("console", (msg) => {
      if (msg.type() === "error") console.log("CONSOLE:", msg.text());
    });
    await page.locator("#welcome-dialog").waitFor({ state: "visible" });
    await page.screenshot({
      path: path.join(root, "assets", "primeira-abertura.png"),
      mask: [page.locator("#welcome-path")],
      maskColor: "#2b2e33",
    });
    await page.click("#welcome-finish");
    await page.locator("#welcome-dialog").waitFor({ state: "hidden" });
    await page.screenshot({
      path: path.join(root, "assets", "screenshot.png"),
      mask: [page.locator("#destination-path")],
      maskColor: "#2b2e33",
    });
    await page.click("#add-link");
    await page.fill("#link-input", "file:///not-allowed");
    await page.click("#analyze-link");
    await page
      .locator("#analysis-status")
      .filter({ hasText: "Não foi possível" })
      .waitFor();
    assert.equal((await page.locator(".toast.error").count()) > 0, true);
    await page.click('[data-close="link-dialog"]');
    await page.click('.nav[data-view="settings"]');
    await page.selectOption('[name="format"]', "flac");
    await page.click('button[form="settings-form"]');
    await page.waitForFunction(
      () => document.querySelector("#current-format").textContent === "FLAC",
    );
    await page.selectOption('[name="theme"]', "light");
    await page.click('button[form="settings-form"]');
    await page.waitForFunction(
      () => document.documentElement.dataset.theme === "light",
    );
    await page.selectOption('[name="theme"]', "dark");
    await page.selectOption('[name="format"]', "mp3");
    await page.click('button[form="settings-form"]');
    await page.click('.nav[data-view="about"]');
    await page
      .locator("#diagnostics")
      .filter({ hasText: "Disponível" })
      .waitFor();
    assert.match(await page.locator("#diagnostics").innerText(), /yt-dlp/);
    const file = path.join(dir, "Tom de teste 440 Hz.wav");
    const { run } = require("../src/core");
    await run(
      path.join(
        root,
        "bin",
        "ffmpeg" + (process.platform === "win32" ? ".exe" : ""),
      ),
      [
        "-nostdin",
        "-loglevel",
        "error",
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=440:duration=2",
        file,
      ],
    );
    await instance.evaluate(({ dialog }, selected) => {
      dialog.showOpenDialog = async () => ({
        canceled: false,
        filePaths: [selected],
      });
    }, file);
    await page.click('.nav[data-view="queue"]');
    await page.click("#import-local");
    await page.locator(".track").waitFor();
    await page.click('.track [data-action="edit"]');
    await page.fill('#tags-form [name="title"]', "Tom de teste — 440 Hz");
    await page.fill('#tags-form [name="artist"]', "Validação real");
    await page.click('#tags-form button[type="submit"]');
    await page.locator("#tags-dialog").waitFor({ state: "hidden" });
    await page.click("#start-all");
    await page.locator(".track-status.completed").waitFor({ timeout: 40000 });
    await page.click('.nav[data-view="library"]');
    await page.locator("#library-list .track").waitFor();
    assert.match(
      await page.locator("#library-list").innerText(),
      /Tom de teste/,
    );
    await page.click('#library-list [data-action="listen"]');
    await page.locator("#player").waitFor({ state: "visible" });
    await page.waitForFunction(
      () => document.querySelector("#audio").readyState >= 2,
    );
    await page.click("#player-close");
    await page.fill("#library-search", "não existe");
    assert.equal(await page.locator("#library-list .track").count(), 0);
    await page.fill("#library-search", "");
    await page.screenshot({
      path: path.join(root, ".test-data", "biblioteca-validada.png"),
    });
    await page.click('.nav[data-view="queue"]');
    await instance.evaluate(({ BrowserWindow }) =>
      BrowserWindow.getAllWindows()[0].setSize(920, 650),
    );
    await page.evaluate(
      () =>
        new Promise((resolve) =>
          requestAnimationFrame(() => requestAnimationFrame(resolve)),
        ),
    );
    const overflow = await page.evaluate(() => ({
      page: document.documentElement.scrollWidth > innerWidth,
      sidebar: document.querySelector(".sidebar").scrollHeight > innerHeight,
    }));
    assert.equal(overflow.page, false);
    assert.equal(overflow.sidebar, false);
    assert.deepEqual(errors, []);
    console.log(
      "PASSOU UI: primeira abertura, preferências persistentes, validação de URL, conversão real, tags, biblioteca, reprodução e layout.",
    );
  } finally {
    await instance.close();
  }
}
main().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
