"use strict";
const { contextBridge, ipcRenderer, webUtils } = require("electron");
const methods = [
  "onboarding:finish",
  "state:get",
  "clipboard:read",
  "inspect",
  "inspect:cancel",
  "queue:add",
  "queue:action",
  "queue:move",
  "files:pick",
  "folder:pick",
  "settings:save",
  "file:reveal",
  "folder:open",
  "source:open",
  "cover:pick",
  "tags:save",
  "subscription:add",
  "subscription:action",
  "export",
  "links:import",
  "diagnostics",
  "app:quit",
];
contextBridge.exposeInMainWorld("audioApp", {
  importDropped: async (files) => {
    const paths = files
      .map((file) => webUtils.getPathForFile(file))
      .filter(Boolean);
    const r = await ipcRenderer.invoke("files:drop", paths);
    if (!r.ok) throw Error(r.error);
    return r.value;
  },
  invoke: async (method, ...args) => {
    if (!methods.includes(method)) throw Error("Método não permitido.");
    const r = await ipcRenderer.invoke(method, ...args);
    if (!r.ok) throw Error(r.error);
    return r.value;
  },
  on: (event, handler) => {
    if (!["state", "notice", "clipboard:link"].includes(event))
      throw Error("Evento inválido.");
    const listener = (_event, value) => handler(value);
    ipcRenderer.on(event, listener);
    return () => ipcRenderer.removeListener(event, listener);
  },
});
