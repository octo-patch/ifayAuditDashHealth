"use strict";

const { contextBridge, ipcRenderer } = require("electron");

// Expose a minimal, safe API to the renderer
const bridge = {
  platform: {
    getVersion: () => ipcRenderer.invoke("get-version"),
    getApiUrl: () => ipcRenderer.invoke("get-api-url"),
    secureStore: {
      set: async (key, value) => ipcRenderer.invoke("secure-store:set", { key, value }),
      get: async (key) => ipcRenderer.invoke("secure-store:get", { key }),
      delete: async (key) => ipcRenderer.invoke("secure-store:delete", { key }),
    },
  },
};

contextBridge.exposeInMainWorld("ifay", bridge);
contextBridge.exposeInMainWorld("htas", bridge);
