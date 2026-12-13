"use strict";
const api = window.audioApp;
const $ = (s, root = document) => root.querySelector(s);
const $$ = (s, root = document) => [...root.querySelectorAll(s)];
const esc = (value) =>
  String(value ?? "").replace(
    /[&<>"']/g,
    (c) =>
      ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[
        c
      ],
  );
const paths = {
  layers:
    '<path d="m12 3 9 5-9 5-9-5 9-5Z"/><path d="m3 12 9 5 9-5M3 16l9 5 9-5"/>',
  music:
    '<path d="M9 18V5l12-2v13M9 8l12-2"/><ellipse cx="6" cy="18" rx="3" ry="3"/><ellipse cx="18" cy="16" rx="3" ry="3"/>',
  radio:
    '<circle cx="12" cy="12" r="2"/><path d="M7.8 7.8a6 6 0 0 0 0 8.4m8.4-8.4a6 6 0 0 1 0 8.4M5 5a10 10 0 0 0 0 14M19 5a10 10 0 0 1 0 14"/>',
  sliders:
    '<path d="M4 7h5m4 0h7M4 17h9m4 0h3"/><circle cx="11" cy="7" r="2"/><circle cx="15" cy="17" r="2"/>',
  info: '<circle cx="12" cy="12" r="9"/><path d="M12 11v6m0-10h.01"/>',
  shield:
    '<path d="m12 3 8 3v6c0 5-8 9-8 9S4 17 4 12V6l8-3Z"/><path d="m8 12 3 3 5-6"/>',
  folder: '<path d="M3 7V5h6l2 2h10v13H3V7Z"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  link: '<path d="m10 14 4-4m-7 6-1 1a4 4 0 0 1-6-6l4-4a4 4 0 0 1 6 0m1 1 1-1a4 4 0 0 1 6 6l-4 4a4 4 0 0 1-6 0" transform="translate(2 0)"/>',
  "arrow-right": '<path d="M4 12h16m-6-6 6 6-6 6"/>',
  "arrow-up-right": '<path d="M6 18 18 6M6 6h12v12"/>',
  download: '<path d="M12 3v12m-5-5 5 5 5-5M4 16v5h16v-5"/>',
  "check-circle": '<circle cx="12" cy="12" r="9"/><path d="m8 12 3 3 5-6"/>',
  "chevron-down": '<path d="m6 9 6 6 6-6"/>',
  "file-plus": '<path d="M14 2H5v20h14V7l-5-5Zm0 0v6h5M8 15h8m-4-4v8"/>',
  upload: '<path d="M12 16V4m-5 5 5-5 5 5M4 17v4h16v-4"/>',
  export: '<path d="M14 3h7v7m0-7L11 13M9 5H3v16h16v-6"/>',
  pause: '<path d="M8 5v14M16 5v14"/>',
  play: '<path d="m8 4 12 8-12 8V4Z"/>',
  check: '<path d="m5 12 4 4L19 6"/>',
  x: '<path d="m6 6 12 12M6 18 18 6"/>',
  search: '<circle cx="10" cy="10" r="6"/><path d="m15 15 6 6"/>',
  image:
    '<rect x="3" y="3" width="18" height="18" rx="3"/><circle cx="8" cy="8" r="1"/><path d="m3 17 5-5 4 4 4-6 5 6"/>',
  edit: '<path d="m4 16 12-12 4 4L8 20H4v-4Zm10-10 4 4"/>',
  more: '<circle cx="5" cy="12" r="1"/><circle cx="12" cy="12" r="1"/><circle cx="19" cy="12" r="1"/>',
  retry: '<path d="M3 10a9 9 0 1 1 1 8M3 3v7h7"/>',
  up: '<path d="m6 14 6-6 6 6"/>',
  down: '<path d="m6 10 6 6 6-6"/>',
  trash: '<path d="M3 6h18M9 6V3h6v3M5 6l1 15h12l1-15M10 10v7m4-7v7"/>',
};
function ico(name) {
  return `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${paths[name] || paths.music}</svg>`;
}
function icons(root = document) {
  $$("[data-icon]", root).forEach((el) => {
    el.innerHTML = ico(el.dataset.icon);
  });
}
function toast(message, error = false) {
  const el = document.createElement("div");
  el.className = "toast" + (error ? " error" : "");
  el.setAttribute("role", error ? "alert" : "status");
  el.innerHTML =
    ico(error ? "info" : "check-circle") + `<span>${esc(message)}</span>`;
  $("#toast-region").append(el);
  setTimeout(() => el.remove(), error ? 8500 : 4200);
}
async function call(name, ...args) {
  return api.invoke(name, ...args);
}
async function safe(fn) {
  try {
    return await fn();
  } catch (e) {
    toast(e.message, true);
  }
}
const statusText = {
  paused: "Pausada",
  queued: "Na fila",
  downloading: "Baixando",
  converting: "Convertendo",
  completed: "Concluída",
  failed: "Erro no download",
  cancelled: "Cancelada",
};
const active = (j) =>
  ["queued", "downloading", "converting"].includes(j.status);
let state,
  view = "queue",
  filter = "all",
  selection = new Set(),
  results = [],
  editingId = "",
  editingCover = "",
  analyzing = false,
  subscriptionMode = false,
  diagnosticsLoaded = false;
const fmtTime = (n) =>
  n
    ? `${Math.floor(n / 60)}:${String(Math.floor(n % 60)).padStart(2, "0")}`
    : "—";
const fmtSize = (n) =>
  !n
    ? ""
    : n >= 1048576
      ? (n / 1048576).toFixed(1) + " MiB"
      : Math.round(n / 1024) + " KiB";
const fmtDate = (s) =>
  s ? new Date(s).toLocaleString("pt-BR") : "Ainda não verificada";
function visibleQueue() {
  return state.jobs.filter(
    (j) =>
      filter === "all" ||
      (filter === "active" ? active(j) : j.status === filter),
  );
}
function art(j) {
  const hue = [...j.title].reduce((n, c) => n + c.charCodeAt(0), 0) % 360;
  return `<span class="track-art" style="--art-hue:${hue}">${j.thumbnail ? `<img src="${esc(j.thumbnail)}" alt="" loading="lazy" referrerpolicy="no-referrer">` : ico("music")}</span>`;
}
function track(j, library = false) {
  const isActive = ["downloading", "converting"].includes(j.status);
  const mainAction =
    j.status === "completed" ? "listen" : active(j) ? "pause" : "start";
  const mainIcon =
    mainAction === "pause" ? "pause" : j.status === "failed" ? "retry" : "play";
  const mainLabel =
    mainAction === "listen"
      ? "Ouvir"
      : mainAction === "pause"
        ? "Pausar"
        : "Iniciar / tentar novamente";
  return `<article class="track${selection.has(j.id) ? " selected" : ""}" data-id="${j.id}">${library ? "" : `<label class="track-select"><input type="checkbox" data-select="${j.id}" aria-label="Selecionar ${esc(j.title)}" ${selection.has(j.id) ? "checked" : ""}></label>`}<div class="track-main">${art(j)}<div><strong title="${esc(j.title)}">${esc(j.title)}</strong><small>${esc(j.artist || "Artista não informado")} <span>·</span> ${library ? esc(j.album || "Sem álbum") : esc(j.source)} ${j.duration ? "<span>·</span> " + fmtTime(j.duration) : ""}</small></div></div><div class="track-format"><b>${esc(j.options.format.toUpperCase())}</b><small>${j.status === "completed" ? fmtSize(j.bytes) : ["flac", "wav", "original"].includes(j.options.format) ? "Áudio" : j.options.bitrate + " kbps"}</small></div><div class="track-status ${j.status}"><span><i class="status-dot"></i>${statusText[j.status] || j.status}${isActive && j.progress ? ` <b>${Math.round(j.progress)}%</b>` : ""}</span>${isActive ? `<div class="progress"><i style="width:${Math.max(2, j.progress)}%"></i></div><small>${j.speed ? fmtSize(j.speed) + "/s" : "Processando áudio"}${j.eta ? " · " + fmtTime(j.eta) : ""}</small>` : j.status === "failed" ? `<button class="error-details" data-action="logs">Ver detalhes</button>` : ""}</div><div class="track-actions"><button class="icon-button action-play" data-action="${mainAction}" title="${mainLabel}" aria-label="${mainLabel}">${ico(mainIcon)}</button>${j.status === "completed" ? `<button class="icon-button" data-action="reveal" title="Mostrar arquivo" aria-label="Mostrar arquivo">${ico("folder")}</button>` : ""}<button class="icon-button" data-action="edit" title="Editar tags e capa" aria-label="Editar tags e capa">${ico("edit")}</button><button class="icon-button" data-action="menu" title="Mais opções" aria-label="Mais opções">${ico("more")}</button></div></article>`;
}
function renderQueue() {
  const jobs = visibleQueue();
  $("#queue-list").innerHTML = jobs.map((j) => track(j)).join("");
  $("#queue-empty").classList.toggle("hidden", jobs.length > 0);
  if (!jobs.length && state.jobs.length) {
    $("#queue-empty h2").textContent = "Nenhuma faixa neste filtro.";
    $("#queue-empty p").textContent =
      "Troque o filtro para ver as outras faixas.";
  } else {
    $("#queue-empty h2").textContent = "Sua próxima favorita começa aqui.";
    $("#queue-empty p").innerHTML =
      "Adicione um link ou arraste arquivos para a janela.<br>A gente cuida do áudio, da capa e dos detalhes.";
  }
  $("#queue-count").textContent = state.jobs.filter(
    (j) => j.status !== "completed",
  ).length;
  $("#library-count").textContent = state.jobs.filter(
    (j) => j.status === "completed",
  ).length;
  $("#stat-total").textContent = state.jobs.filter((j) =>
    ["paused", "queued"].includes(j.status),
  ).length;
  $("#stat-active").textContent = state.jobs.filter((j) =>
    ["downloading", "converting"].includes(j.status),
  ).length;
  $("#stat-done").textContent = state.jobs.filter(
    (j) => j.status === "completed",
  ).length;
  $("#tab-count").textContent = state.jobs.length;
  $("#current-format").textContent = state.settings.format.toUpperCase();
  $("#current-quality").textContent = ["flac", "wav", "original"].includes(
    state.settings.format,
  )
    ? "Qualidade da fonte"
    : state.settings.bitrate + " kbps · alta qualidade";
  $("#selection-info").textContent = selection.size
    ? `${selection.size} faixa${selection.size > 1 ? "s selecionadas" : " selecionada"}`
    : `${state.jobs.length} faixa${state.jobs.length !== 1 ? "s" : ""} · nenhuma selecionada`;
  $("#remove-selected").disabled = !selection.size;
  $("#select-all").checked =
    jobs.length > 0 && jobs.every((j) => selection.has(j.id));
  $("#select-all").indeterminate =
    jobs.some((j) => selection.has(j.id)) && !$("#select-all").checked;
  $("#destination-path").textContent = state.settings.outputDir;
  $("#destination-path").title = state.settings.outputDir;
  const n = state.jobs.filter((j) =>
    ["downloading", "converting"].includes(j.status),
  ).length;
  $("#engine-status").innerHTML =
    `<i class="dot${n ? " pulse" : ""}"></i> ${n ? `${n} áudio${n > 1 ? "s" : ""} em andamento` : "Pronto para o próximo play"}`;
}
function renderLibrary() {
  const q = $("#library-search").value.trim().toLocaleLowerCase();
  let list = state.jobs.filter(
    (j) =>
      j.status === "completed" &&
      [j.title, j.artist, j.album].join(" ").toLocaleLowerCase().includes(q),
  );
  const sort = $("#library-sort").value;
  list.sort((a, b) =>
    sort === "recent"
      ? String(b.completedAt).localeCompare(a.completedAt)
      : a[sort].localeCompare(b[sort], "pt-BR"),
  );
  $("#library-list").innerHTML = list.map((j) => track(j, true)).join("");
  $("#library-empty").classList.toggle("hidden", !!list.length);
}
function renderSubscriptions() {
  $("#subscription-empty").classList.toggle(
    "hidden",
    !!state.subscriptions.length,
  );
  $("#subscription-list").innerHTML = state.subscriptions
    .map(
      (s) =>
        `<article class="subscription-card" data-sub="${s.id}"><div class="sub-icon">${ico("radio")}</div><span class="sub-badge ${s.enabled ? "" : "off"}">${s.enabled ? "Acompanhando" : "Pausado"}</span><h2>${esc(s.title)}</h2><p title="${esc(s.url)}">${esc(s.url)}</p><div class="sub-meta"><span>${s.seen.length} faixas conhecidas</span><span>Última: ${esc(fmtDate(s.checkedAt))}</span></div>${s.error ? `<p class="error-text">${esc(s.error)}</p>` : ""}<div class="sub-actions"><button class="button subtle" data-sub-action="check" ${state.checking ? "disabled" : ""}>${ico("retry")}Verificar</button><button class="icon-button" data-sub-action="toggle" aria-label="${s.enabled ? "Pausar" : "Ativar"} acompanhamento">${ico(s.enabled ? "pause" : "play")}</button><button class="icon-button" data-sub-action="remove" aria-label="Remover acompanhamento">${ico("trash")}</button></div></article>`,
    )
    .join("");
}
function applyState(value) {
  state = value;
  selection = new Set(
    [...selection].filter((id) => state.jobs.some((j) => j.id === id)),
  );
  document.documentElement.dataset.theme = state.settings.theme;
  renderQueue();
  if (view === "library") renderLibrary();
  if (view === "subscriptions") renderSubscriptions();
}
function setView(next) {
  if (
    !["queue", "library", "subscriptions", "settings", "about"].includes(next)
  )
    return;
  view = next;
  $$(".view").forEach((el) =>
    el.classList.toggle("hidden", el.id !== "view-" + next),
  );
  $$(".nav").forEach((el) =>
    el.classList.toggle("active", el.dataset.view === next),
  );
  $("#breadcrumb").textContent = {
    queue: "Fila de downloads",
    library: "Minha biblioteca",
    subscriptions: "Acompanhamentos",
    settings: "Preferências",
    about: "Sobre o Pretinho",
  }[next];
  if (next === "library") renderLibrary();
  if (next === "subscriptions") renderSubscriptions();
  if (next === "settings") fillSettings();
  if (next === "about" && !diagnosticsLoaded) safe(loadDiagnostics);
  $("main").scrollTop = 0;
}
function fillSettings() {
  const f = $("#settings-form");
  for (const [key, value] of Object.entries(state.settings)) {
    const el = f.elements.namedItem(key);
    if (el) {
      if (el.type === "checkbox") el.checked = value;
      else el.value = value;
    }
  }
}
function openLink(value = "", subscribe = false) {
  if ($("#link-dialog").open) return;
  results = [];
  subscriptionMode = subscribe;
  $("#link-title").textContent = subscribe
    ? "Acompanhar playlist ou canal"
    : "Adicionar áudio";
  $("#link-input").value = value;
  $("#analysis-results").classList.add("hidden");
  $("#analysis-status").textContent =
    "Vídeos, playlists e canais públicos de fontes compatíveis.";
  $("#subscribe-after").checked = subscribe;
  $("#result-search").value = "";
  $("#link-dialog").showModal();
  $("#link-input").focus();
}
function closeDialog(id) {
  if (id === "link-dialog" && analyzing) safe(() => call("inspect:cancel"));
  $("#" + id).close();
}
function renderResults() {
  const q = $("#result-search").value.toLocaleLowerCase();
  $("#result-list").innerHTML = results
    .flatMap((r, ri) =>
      r.entries
        .map((e, ei) => ({ e, ri, ei }))
        .filter(({ e }) =>
          (e.title + " " + e.artist).toLocaleLowerCase().includes(q),
        )
        .map(
          ({ e, ri, ei }) =>
            `<label class="result-row"><input type="checkbox" data-result="${ri}:${ei}" ${r.selected.has(ei) ? "checked" : ""}>${art(e)}<span><strong>${esc(e.title)}</strong><small>${esc(e.artist || e.source)}</small></span><small>${fmtTime(e.duration)}</small></label>`,
        ),
    )
    .join("");
  const total = results.reduce((n, r) => n + r.entries.length, 0),
    selected = results.reduce((n, r) => n + r.selected.size, 0);
  $("#result-count").textContent = `${selected} de ${total} faixas`;
  $("#confirm-add").disabled = !selected;
  $("#result-select-all").checked = selected === total;
  $("#result-select-all").indeterminate = selected > 0 && selected < total;
  $("#subscribe-after").disabled = !results.some((r) => r.isPlaylist);
}
async function analyze() {
  if (analyzing) return;
  const urls = [
    ...new Set(
      $("#link-input")
        .value.split(/\s+/)
        .map((s) => s.trim())
        .filter(Boolean),
    ),
  ];
  if (!urls.length) {
    toast("Cole ao menos um link.", true);
    return;
  }
  if (urls.length > 50) {
    toast("Adicione até 50 links de cada vez.", true);
    return;
  }
  analyzing = true;
  results = [];
  $("#analysis-results").classList.add("hidden");
  $("#analyze-link").disabled = true;
  $("#analyze-link").innerHTML = '<span class="spinner"></span>Analisando';
  try {
    for (let i = 0; i < urls.length && $("#link-dialog").open; i++) {
      $("#analysis-status").textContent =
        `Analisando link ${i + 1} de ${urls.length}… Playlists grandes podem demorar.`;
      try {
        const r = await call("inspect", urls[i]);
        results.push({ ...r, selected: new Set(r.entries.map((_e, i) => i)) });
      } catch (e) {
        toast(e.message, true);
      }
    }
    if (results.length) {
      $("#analysis-results").classList.remove("hidden");
      renderResults();
    }
    $("#analysis-status").textContent = results.length
      ? "Confira as faixas antes de adicionar."
      : "Não foi possível analisar. Confira o endereço e sua conexão.";
  } finally {
    analyzing = false;
    $("#analyze-link").disabled = false;
    $("#analyze-link").innerHTML = ico("search") + "Analisar links";
  }
}
async function confirmAdd() {
  const button = $("#confirm-add");
  button.disabled = true;
  try {
    let total = 0,
      skipped = 0;
    for (const r of results) {
      if (r.selected.size) {
        const added = await call("queue:add", r.id, [...r.selected]);
        total += added.ids.length;
        skipped += added.skipped;
      }
      if ($("#subscribe-after").checked && r.isPlaylist)
        await call("subscription:add", r.id);
    }
    $("#link-dialog").close();
    setView(subscriptionMode ? "subscriptions" : "queue");
    toast(
      `${total} faixa${total !== 1 ? "s adicionadas" : " adicionada"}${skipped ? ` · ${skipped} duplicada(s) ignorada(s)` : ""}.`,
    );
  } finally {
    button.disabled = false;
  }
}
function confirm(title, message, label = "Remover") {
  return new Promise((resolve) => {
    $("#confirm-title").textContent = title;
    $("#confirm-message").textContent = message;
    $("#confirm-yes").textContent = label;
    const dialog = $("#confirm-dialog");
    dialog.showModal();
    $("#confirm-yes").onclick = () => {
      dialog.returnValue = "yes";
      dialog.close();
    };
    $("#confirm-no").onclick = () => {
      dialog.returnValue = "no";
      dialog.close();
    };
    dialog.addEventListener(
      "close",
      () => resolve(dialog.returnValue === "yes"),
      { once: true },
    );
    dialog.returnValue = "";
  });
}
async function edit(j) {
  if (["downloading", "converting"].includes(j.status)) {
    toast("Pause a faixa para editar as informações.", true);
    return;
  }
  editingId = j.id;
  editingCover = "";
  const f = $("#tags-form");
  for (const key of ["title", "artist", "album", "genre", "date", "track"])
    f.elements.namedItem(key).value =
      j.tags[key] ?? j[key] ?? (key === "track" ? j.index || "" : "");
  $("#cover-info").textContent = j.options.cover
    ? "A capa da fonte será mantida, quando disponível."
    : "Sem capa personalizada selecionada.";
  $("#tags-dialog").showModal();
}
function listen(j) {
  $("#audio").src = `pretinho://app/media?id=${encodeURIComponent(j.id)}`;
  $("#player-title").textContent = j.title;
  $("#player-artist").textContent = j.artist;
  $("#player").classList.remove("hidden");
  safe(() => $("#audio").play());
}
function showMenu(button, j) {
  $(".context-menu")?.remove();
  const menu = document.createElement("div");
  menu.className = "context-menu";
  menu.innerHTML = `<button data-menu="logs">${ico("info")}Ver detalhes</button>${!j.localPath ? `<button data-menu="source">${ico("arrow-up-right")}Abrir origem</button>` : ""}<button data-menu="up">${ico("up")}Mover para cima</button><button data-menu="down">${ico("down")}Mover para baixo</button><button data-menu="cancel">${ico("x")}Cancelar download</button><button data-menu="remove">${ico("trash")}Remover da lista</button>`;
  document.body.append(menu);
  const r = button.getBoundingClientRect();
  menu.style.top =
    Math.min(r.bottom + 4, innerHeight - menu.offsetHeight - 12) + "px";
  menu.style.left = Math.max(8, r.right - 220) + "px";
  menu.onclick = (e) => {
    const action = e.target.closest("[data-menu]")?.dataset.menu;
    if (action) {
      menu.remove();
      safe(() => trackAction(j.id, action));
    }
  };
}
async function trackAction(id, action, button) {
  const j = state.jobs.find((j) => j.id === id);
  if (!j) return;
  if (action === "listen") return listen(j);
  if (action === "edit") return edit(j);
  if (action === "reveal") return call("file:reveal", id);
  if (action === "source") return call("source:open", id);
  if (action === "menu") return showMenu(button, j);
  if (action === "logs") {
    $("#log-title").textContent = j.title;
    $("#log-content").textContent =
      `${j.message}\n\n${j.logs.join("\n") || "Nenhum registro de processamento ainda."}${j.outputPath ? "\n\nDestino: " + j.outputPath : ""}`;
    return $("#logs-dialog").showModal();
  }
  if (action === "up" || action === "down")
    return call("queue:move", id, action === "up" ? -1 : 1);
  if (
    action === "remove" &&
    !(await confirm(
      "Remover esta faixa da lista?",
      "A música salva e os arquivos parciais serão preservados. Pause downloads em andamento antes de remover.",
    ))
  )
    return;
  return call("queue:action", action, [id]);
}
async function loadDiagnostics() {
  $("#diagnostics").textContent = "Verificando…";
  const d = await call("diagnostics");
  diagnosticsLoaded = true;
  $("#diagnostics").innerHTML =
    d.tools
      .map(
        (t) =>
          `<div class="diagnostic-row"><span class="${t.ok ? "green-text" : "error-text"}">${ico(t.ok ? "check-circle" : "info")}${t.ok ? "Disponível" : "Indisponível"}</span><strong>${esc(t.name)}</strong><code>${esc(t.version)}</code></div>`,
      )
      .join("") +
    `<div class="field-note">Electron ${esc(d.electron)} · ${esc(d.platform)}</div><div class="data-path">${esc(d.dataDir)}</div>`;
}
function events() {
  $("#welcome-dialog").addEventListener("cancel", (e) => e.preventDefault());
  $("#welcome-choose").onclick = () =>
    safe(async () => {
      const outputDir = await call("folder:pick");
      if (outputDir) {
        await call("settings:save", { outputDir });
        $("#welcome-path").textContent = outputDir;
      }
    });
  $("#welcome-finish").onclick = () =>
    safe(async () => {
      await call("onboarding:finish");
      $("#welcome-dialog").close();
    });
  document.addEventListener("click", (e) => {
    const nav = e.target.closest("[data-view]");
    if (nav) setView(nav.dataset.view);
    const close = e.target.closest("[data-close]");
    if (close) closeDialog(close.dataset.close);
    const action = e.target.closest("[data-action]");
    if (action)
      safe(() =>
        trackAction(
          action.closest("[data-id]").dataset.id,
          action.dataset.action,
          action,
        ),
      );
    if (
      !e.target.closest(".context-menu") &&
      !e.target.closest('[data-action="menu"]')
    )
      $(".context-menu")?.remove();
  });
  $("#add-link").onclick = $("#empty-add").onclick = () => openLink();
  $("#subscribe-link").onclick = () => openLink("", true);
  $("#quick-go").onclick = () => {
    openLink($("#quick-url").value);
    if ($("#quick-url").value.trim()) safe(analyze);
  };
  $("#quick-url").onkeydown = (e) => {
    if (e.key === "Enter") $("#quick-go").click();
  };
  $("#analyze-link").onclick = () => safe(analyze);
  $("#confirm-add").onclick = () => safe(confirmAdd);
  $("#result-search").oninput = renderResults;
  $("#result-select-all").onchange = (e) => {
    results.forEach(
      (r) =>
        (r.selected = new Set(
          e.target.checked ? r.entries.map((_e, i) => i) : [],
        )),
    );
    renderResults();
  };
  $("#result-list").onchange = (e) => {
    if (!e.target.dataset.result) return;
    const [ri, ei] = e.target.dataset.result.split(":").map(Number);
    if (e.target.checked) results[ri].selected.add(ei);
    else results[ri].selected.delete(ei);
    renderResults();
  };
  $("#queue-tabs").onclick = (e) => {
    const b = e.target.closest("[data-filter]");
    if (!b) return;
    filter = b.dataset.filter;
    $$("#queue-tabs button").forEach((el) =>
      el.classList.toggle("active", el === b),
    );
    renderQueue();
  };
  $("#queue-list").onchange = (e) => {
    const id = e.target.dataset.select;
    if (!id) return;
    if (e.target.checked) selection.add(id);
    else selection.delete(id);
    renderQueue();
  };
  $("#select-all").onchange = (e) => {
    visibleQueue().forEach((j) =>
      e.target.checked ? selection.add(j.id) : selection.delete(j.id),
    );
    renderQueue();
  };
  $("#start-all").onclick = () =>
    safe(() => call("queue:action", "start", [...selection]));
  $("#pause-all").onclick = () =>
    safe(() => call("queue:action", "pause", [...selection]));
  $("#remove-selected").onclick = () =>
    safe(async () => {
      if (
        selection.size &&
        (await confirm(
          "Remover faixas selecionadas?",
          "Apenas os registros serão removidos. Arquivos salvos e parciais serão preservados.",
        ))
      ) {
        await call("queue:action", "remove", [...selection]);
        selection.clear();
        renderQueue();
      }
    });
  $("#import-local").onclick = () =>
    safe(async () => {
      const r = await call("files:pick");
      if (r)
        toast(
          `${r.ids.length} arquivo(s) adicionado(s); ${r.skipped} duplicado(s).`,
        );
    });
  $("#import-links").onclick = () =>
    safe(async () => {
      const text = await call("links:import");
      if (text) openLink(text);
    });
  $("#export-queue").onclick = () =>
    safe(async () => {
      if (await call("export", "csv", [...selection])) toast("Fila exportada.");
    });
  $("#export-m3u").onclick = () =>
    safe(async () => {
      if (await call("export", "m3u")) toast("Playlist M3U exportada.");
    });
  $("#open-folder").onclick = $("#destination-path").onclick = () =>
    safe(() => call("folder:open"));
  $("#change-destination").onclick = () =>
    safe(async () => {
      const outputDir = await call("folder:pick");
      if (outputDir) {
        await call("settings:save", { outputDir });
        toast("Destino atualizado para as próximas faixas.");
      }
    });
  $("#quick-format").onclick = () => {
    setView("settings");
    $('#settings-form [name="format"]').focus();
  };
  $("#settings-folder").onclick = () =>
    safe(async () => {
      const dir = await call("folder:pick");
      if (dir) $('#settings-form [name="outputDir"]').value = dir;
    });
  $("#settings-form").onsubmit = (e) => {
    e.preventDefault();
    safe(async () => {
      const data = {};
      for (const el of e.target.elements)
        if (el.name)
          data[el.name] =
            el.type === "checkbox"
              ? el.checked
              : [
                    "bitrate",
                    "concurrency",
                    "retries",
                    "speedLimit",
                    "subscriptionMinutes",
                  ].includes(el.name)
                ? Number(el.value)
                : el.value;
      await call("settings:save", data);
      toast("Preferências salvas.");
    });
  };
  $("#library-search").oninput = $("#library-sort").onchange = renderLibrary;
  $("#pick-cover").onclick = () =>
    safe(async () => {
      const cover = await call("cover:pick");
      if (cover) {
        editingCover = cover;
        $("#cover-info").textContent =
          "Nova capa selecionada: " + cover.split(/[\\/]/).pop();
      }
    });
  $("#tags-form").onsubmit = (e) => {
    e.preventDefault();
    safe(async () => {
      const b = $('button[type="submit"]', e.target);
      b.disabled = true;
      try {
        const tags = Object.fromEntries(new FormData(e.target));
        await call("tags:save", editingId, tags, editingCover);
        $("#tags-dialog").close();
        toast("Informações salvas.");
      } finally {
        b.disabled = false;
      }
    });
  };
  $("#subscription-list").onclick = (e) => {
    const b = e.target.closest("[data-sub-action]");
    if (!b) return;
    safe(async () => {
      if (
        b.dataset.subAction === "remove" &&
        !(await confirm(
          "Parar de acompanhar esta fonte?",
          "As faixas já adicionadas e os arquivos salvos serão mantidos.",
        ))
      )
        return;
      await call(
        "subscription:action",
        b.closest("[data-sub]").dataset.sub,
        b.dataset.subAction,
      );
    });
  };
  $("#refresh-diagnostics").onclick = () => safe(loadDiagnostics);
  $("#player-close").onclick = () => {
    $("#audio").pause();
    $("#audio").removeAttribute("src");
    $("#audio").load();
    $("#player").classList.add("hidden");
  };
  $("#audio").onerror = () =>
    toast(
      "Não foi possível reproduzir esse arquivo. Confira se ele ainda está na pasta de destino ou use um player compatível.",
      true,
    );
  $("#link-dialog").addEventListener("cancel", () => {
    if (analyzing) safe(() => call("inspect:cancel"));
  });
  document.addEventListener("keydown", (e) => {
    const editing = /INPUT|TEXTAREA|SELECT/.test(
      document.activeElement?.tagName,
    );
    if (
      (e.ctrlKey || e.metaKey) &&
      e.key.toLowerCase() === "v" &&
      !editing &&
      !$("dialog[open]")
    ) {
      e.preventDefault();
      safe(async () => openLink(await call("clipboard:read")));
    }
    if ((e.ctrlKey || e.metaKey) && e.key === "," && !$("dialog[open]")) {
      e.preventDefault();
      setView("settings");
    }
  });
  let dragCount = 0;
  document.addEventListener("dragenter", (e) => {
    e.preventDefault();
    dragCount++;
    $("#drop-overlay").classList.remove("hidden");
  });
  document.addEventListener("dragover", (e) => e.preventDefault());
  document.addEventListener("dragleave", () => {
    if (--dragCount <= 0) $("#drop-overlay").classList.add("hidden");
  });
  document.addEventListener("drop", (e) => {
    e.preventDefault();
    dragCount = 0;
    $("#drop-overlay").classList.add("hidden");
    if (e.dataTransfer.files.length)
      safe(async () => {
        const r = await api.importDropped([...e.dataTransfer.files]);
        toast(`${r.ids.length} arquivo(s) adicionado(s).`);
      });
    else {
      const text =
        e.dataTransfer.getData("text/uri-list") ||
        e.dataTransfer.getData("text/plain");
      if (text)
        openLink(
          text
            .split("\n")
            .filter((s) => !s.startsWith("#"))
            .join("\n"),
        );
    }
  });
}
$("#view-queue .heading").after($(".destination"));
$("#change-destination").innerHTML = "Escolher pasta " + ico("folder");
icons();
events();
api.on("state", applyState);
api.on("notice", (message) => toast(message, true));
api.on("clipboard:link", (value) => {
  if (!$("dialog[open]")) openLink(value);
  else toast("Novo link copiado. Use Ctrl+V para adicioná-lo depois.");
});
safe(async () => {
  applyState(await call("state:get"));
  if (state.warning) toast(state.warning, true);
  if (!state.onboarded) {
    $("#welcome-path").textContent = state.settings.outputDir;
    $("#welcome-dialog").showModal();
  }
});
