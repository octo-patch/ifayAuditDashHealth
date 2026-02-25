"use strict";

const { app, BrowserWindow, Menu, shell, dialog, Tray, nativeImage, ipcMain, session, safeStorage } = require("electron");
const { spawn } = require("child_process");
const path = require("path");
const http = require("http");
const fs = require("fs");
const crypto = require("crypto");
const log = require("electron-log");

// ── App icon ─────────────────────────────────────────────────────────────────
const APP_ICON = path.join(__dirname, "assets", "icon.png");
const APP_NAME = "Htas Platform";
const SECURE_STORE_FILE = "secure_store.v1.json";

// ── Paths ────────────────────────────────────────────────────────────────────
const IS_DEV = !app.isPackaged;

function resourcePath(...segments) {
  if (IS_DEV) return path.join(__dirname, "staged", ...segments);
  return path.join(process.resourcesPath, ...segments);
}

const BACKEND_DIR = resourcePath("backend");
const DASHBOARD_DIR = resourcePath("dashboard");

function backendBinary() {
  const name = process.platform === "win32" ? "ifay_platform.exe" : "ifay_platform";
  return path.join(BACKEND_DIR, name);
}

// ── Configuration ────────────────────────────────────────────────────────────
const BACKEND_PORT = parseInt(process.env.IFAY_PLATFORM_PORT || "8090", 10);
const DASHBOARD_PORT = parseInt(process.env.IFAY_DASHBOARD_PORT || "3000", 10);
const BACKEND_HOST = "127.0.0.1";

function parsePinnedCertFingerprints() {
  const raw = process.env.IFAY_TLS_PINNED_CERT_SHA256 || "";
  return raw
    .split(",")
    .map((value) => value.trim().toLowerCase())
    .filter((value) => value.length > 0);
}

function secureStorePath() {
  return path.join(app.getPath("userData"), SECURE_STORE_FILE);
}

function readSecureStore() {
  const filePath = secureStorePath();
  if (!fs.existsSync(filePath)) return {};
  const encryptedPayload = fs.readFileSync(filePath, "utf8");
  if (!encryptedPayload) return {};
  if (!safeStorage.isEncryptionAvailable()) {
    throw new Error("OS-backed encryption is not available on this machine.");
  }

  const decrypted = safeStorage.decryptString(Buffer.from(encryptedPayload, "base64"));
  const parsed = JSON.parse(decrypted);
  if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
  return parsed;
}

function writeSecureStore(values) {
  if (!safeStorage.isEncryptionAvailable()) {
    throw new Error("OS-backed encryption is not available on this machine.");
  }
  const plaintext = JSON.stringify(values);
  const encrypted = safeStorage.encryptString(plaintext).toString("base64");
  fs.writeFileSync(secureStorePath(), encrypted, { encoding: "utf8" });
}

function setSecureValue(key, value) {
  if (!key || typeof key !== "string") {
    throw new Error("secure key must be a non-empty string");
  }
  const store = readSecureStore();
  store[key] = String(value);
  writeSecureStore(store);
}

function getSecureValue(key) {
  if (!key || typeof key !== "string") {
    throw new Error("secure key must be a non-empty string");
  }
  const store = readSecureStore();
  return Object.prototype.hasOwnProperty.call(store, key) ? String(store[key]) : null;
}

function deleteSecureValue(key) {
  if (!key || typeof key !== "string") {
    throw new Error("secure key must be a non-empty string");
  }
  const store = readSecureStore();
  if (Object.prototype.hasOwnProperty.call(store, key)) {
    delete store[key];
    writeSecureStore(store);
  }
}

function sha256File(filePath) {
  const hasher = crypto.createHash("sha256");
  hasher.update(fs.readFileSync(filePath));
  return hasher.digest("hex");
}

function verifyStagedIntegrityOrThrow() {
  const manifestPath = resourcePath("integrity-manifest.json");
  if (!fs.existsSync(manifestPath)) {
    throw new Error(`Missing integrity manifest: ${manifestPath}`);
  }

  const manifest = JSON.parse(fs.readFileSync(manifestPath, "utf8"));
  const files = Array.isArray(manifest.files) ? manifest.files : [];
  if (files.length === 0) {
    throw new Error("Integrity manifest is empty.");
  }

  const failures = [];
  for (const entry of files) {
    const relativePath = String(entry.path || "").replace(/\\/g, "/");
    const expectedHash = String(entry.sha256 || "").toLowerCase();
    const absolutePath = resourcePath(...relativePath.split("/"));
    if (!relativePath || !expectedHash) {
      failures.push(`Invalid manifest entry: ${JSON.stringify(entry)}`);
      continue;
    }
    if (!fs.existsSync(absolutePath)) {
      failures.push(`Missing file: ${relativePath}`);
      continue;
    }
    const actualHash = sha256File(absolutePath);
    if (actualHash !== expectedHash) {
      failures.push(`Hash mismatch: ${relativePath}`);
    }
  }

  if (failures.length > 0) {
    throw new Error(`Integrity verification failed:\n${failures.join("\n")}`);
  }
}

function applySessionSecurityGuards() {
  const pinnedFingerprints = parsePinnedCertFingerprints();

  session.defaultSession.setPermissionRequestHandler((_webContents, _permission, callback) => {
    callback(false);
  });

  app.on("certificate-error", (event, webContents, url, error, certificate, callback) => {
    if (url.startsWith(`http://${BACKEND_HOST}:${DASHBOARD_PORT}`)) {
      event.preventDefault();
      callback(true);
      return;
    }

    if (pinnedFingerprints.length > 0) {
      const fingerprint = String(certificate.fingerprint256 || "").replaceAll(":", "").toLowerCase();
      if (pinnedFingerprints.includes(fingerprint)) {
        event.preventDefault();
        callback(true);
        return;
      }
      log.warn(`TLS pin mismatch for ${url}; cert_error=${error}`);
      callback(false);
      return;
    }

    callback(false);
  });
}

// ── Process management ───────────────────────────────────────────────────────
let backendProcess = null;
let dashboardProcess = null;
let mainWindow = null;
let splashWindow = null;
let isQuitting = false;

// ── Logging ──────────────────────────────────────────────────────────────────
log.transports.file.level = "info";
log.transports.console.level = IS_DEV ? "debug" : "info";

// ── Health check ─────────────────────────────────────────────────────────────
function waitForService(port, label, timeoutMs = 30000) {
  const start = Date.now();
  return new Promise((resolve, reject) => {
    function check() {
      if (Date.now() - start > timeoutMs) {
        return reject(new Error(`${label} did not start within ${timeoutMs}ms`));
      }
      const req = http.get(`http://${BACKEND_HOST}:${port}/`, (res) => {
        res.resume();
        resolve();
      });
      req.on("error", () => setTimeout(check, 500));
      req.setTimeout(2000, () => { req.destroy(); setTimeout(check, 500); });
    }
    check();
  });
}

function waitForBackendHealth(timeoutMs = 30000) {
  const start = Date.now();
  return new Promise((resolve, reject) => {
    function check() {
      if (Date.now() - start > timeoutMs) {
        return reject(new Error(`Backend health check timed out after ${timeoutMs}ms`));
      }
      const req = http.get(`http://${BACKEND_HOST}:${BACKEND_PORT}/health`, (res) => {
        let body = "";
        res.on("data", (chunk) => (body += chunk));
        res.on("end", () => {
          try {
            const json = JSON.parse(body);
            if (json.status === "ok") return resolve();
          } catch (_) {}
          setTimeout(check, 500);
        });
      });
      req.on("error", () => setTimeout(check, 500));
      req.setTimeout(2000, () => { req.destroy(); setTimeout(check, 500); });
    }
    check();
  });
}

// ── Spawn backend ────────────────────────────────────────────────────────────
function startBackend() {
  const bin = backendBinary();
  if (!fs.existsSync(bin)) {
    log.error(`Backend binary not found: ${bin}`);
    dialog.showErrorBox(APP_NAME, `Backend binary not found:\n${bin}\n\nRun 'npm run dist' to build.`);
    app.quit();
    return null;
  }

  log.info(`Starting backend: ${bin}`);
  const env = {
    ...process.env,
    IFAY_PLATFORM_HOST: BACKEND_HOST,
    IFAY_PLATFORM_PORT: String(BACKEND_PORT),
    IFAY_PLATFORM_DATA_DIR: path.join(app.getPath("userData"), "platform_data"),
    IFAY_PLATFORM_CWD: BACKEND_DIR,
  };

  const child = spawn(bin, [], { cwd: BACKEND_DIR, env, stdio: ["ignore", "pipe", "pipe"] });
  child.stdout.on("data", (d) => log.info(`[backend] ${d.toString().trim()}`));
  child.stderr.on("data", (d) => log.warn(`[backend:err] ${d.toString().trim()}`));
  child.on("exit", (code) => {
    log.info(`Backend exited: code=${code}`);
    if (!isQuitting) {
      dialog.showErrorBox(APP_NAME, `Backend process exited unexpectedly (code ${code}).`);
      app.quit();
    }
  });
  return child;
}

// ── Spawn dashboard (Next.js standalone) ─────────────────────────────────────
function startDashboard() {
  const serverScript = path.join(DASHBOARD_DIR, "server.js");
  if (!fs.existsSync(serverScript)) {
    log.error(`Dashboard server.js not found: ${serverScript}`);
    dialog.showErrorBox(APP_NAME, `Dashboard not found:\n${serverScript}\n\nRun 'npm run dist' to build.`);
    app.quit();
    return null;
  }

  log.info(`Starting dashboard: node ${serverScript}`);
  const env = {
    ...process.env,
    PORT: String(DASHBOARD_PORT),
    HOSTNAME: BACKEND_HOST,
    IFAY_API_BASE_URL: `http://${BACKEND_HOST}:${BACKEND_PORT}`,
    NEXT_PUBLIC_IFAY_API_BASE_URL: `http://${BACKEND_HOST}:${BACKEND_PORT}`,
  };

  const child = spawn(process.execPath.includes("electron") ? "node" : "node", [serverScript], {
    cwd: DASHBOARD_DIR,
    env,
    stdio: ["ignore", "pipe", "pipe"],
  });
  child.stdout.on("data", (d) => log.info(`[dashboard] ${d.toString().trim()}`));
  child.stderr.on("data", (d) => log.warn(`[dashboard:err] ${d.toString().trim()}`));
  child.on("exit", (code) => {
    log.info(`Dashboard exited: code=${code}`);
    if (!isQuitting) {
      dialog.showErrorBox(APP_NAME, `Dashboard process exited unexpectedly (code ${code}).`);
      app.quit();
    }
  });
  return child;
}

// ── Splash screen ────────────────────────────────────────────────────────────
function createSplashWindow() {
  const win = new BrowserWindow({
    width: 480,
    height: 320,
    icon: APP_ICON,
    frame: false,
    transparent: true,
    resizable: false,
    center: true,
    alwaysOnTop: true,
    webPreferences: { nodeIntegration: false, contextIsolation: true },
  });
  win.loadFile(path.join(__dirname, "splash.html"));
  return win;
}

// ── Main window ──────────────────────────────────────────────────────────────
function createMainWindow() {
  const win = new BrowserWindow({
    width: 1440,
    height: 900,
    minWidth: 1024,
    minHeight: 680,
    icon: APP_ICON,
    title: APP_NAME,
    show: false,
    webPreferences: {
      preload: path.join(__dirname, "preload.js"),
      nodeIntegration: false,
      contextIsolation: true,
      sandbox: true,
      webSecurity: true,
      allowRunningInsecureContent: false,
      devTools: IS_DEV,
    },
  });

  win.webContents.setWindowOpenHandler(() => ({ action: "deny" }));
  win.webContents.on("will-navigate", (event, targetUrl) => {
    const appUrl = `http://${BACKEND_HOST}:${DASHBOARD_PORT}`;
    if (!targetUrl.startsWith(appUrl)) {
      event.preventDefault();
      shell.openExternal(targetUrl).catch((error) => {
        log.warn(`Failed to open external URL ${targetUrl}: ${error.message}`);
      });
    }
  });

  win.on("close", (e) => {
    if (!isQuitting) {
      e.preventDefault();
      win.hide();
    }
  });

  return win;
}

// ── Menu ─────────────────────────────────────────────────────────────────────
function buildMenu() {
  const template = [
    {
      label: "File",
      submenu: [
        {
          label: "Developer API",
          click: () => {
            dialog.showMessageBox(mainWindow, {
              type: "info",
              title: "Developer API",
              message: `${APP_NAME} REST API`,
              detail:
                `The backend API is available at:\n\n` +
                `  http://${BACKEND_HOST}:${BACKEND_PORT}\n\n` +
                `Health check:\n  GET /health\n\n` +
                `Score endpoint:\n  POST /score\n\n` +
                `Decisions:\n  GET /decisions?tenant=clinic_ai\n\n` +
                `Full API docs: Help → API Reference`,
            });
          },
        },
        { type: "separator" },
        { role: "quit" },
      ],
    },
    {
      label: "View",
      submenu: [
        { role: "reload" },
        { role: "forceReload" },
        { role: "toggleDevTools" },
        { type: "separator" },
        { role: "resetZoom" },
        { role: "zoomIn" },
        { role: "zoomOut" },
        { type: "separator" },
        { role: "togglefullscreen" },
      ],
    },
    {
      label: "Help",
      submenu: [
        {
          label: "API Reference",
          click: () => {
            const apiDocPath = path.join(__dirname, "API_REFERENCE.md");
            if (fs.existsSync(apiDocPath)) {
              shell.openPath(apiDocPath);
            } else {
              shell.openExternal(`http://${BACKEND_HOST}:${BACKEND_PORT}/health`);
            }
          },
        },
        {
          label: "Open Data Directory",
          click: () => {
            shell.openPath(path.join(app.getPath("userData"), "platform_data"));
          },
        },
        {
          label: "Open Logs",
          click: () => {
            shell.openPath(log.transports.file.getFile().path);
          },
        },
        { type: "separator" },
        {
          label: `About ${APP_NAME} v${app.getVersion()}`,
          click: () => {
            dialog.showMessageBox(mainWindow, {
              type: "info",
              title: "About Htas",
              message: `${APP_NAME} v${app.getVersion()}`,
              detail:
                "Clinical AI Governance & Replay Platform\n\n" +
                "Auditable governance trails for every clinical AI decision.\n" +
                "Score, replay, and verify model outputs with cryptographic integrity.",
            });
          },
        },
      ],
    },
  ];
  Menu.setApplicationMenu(Menu.buildFromTemplate(template));
}

// ── App lifecycle ────────────────────────────────────────────────────────────
app.on("ready", async () => {
  applySessionSecurityGuards();
  buildMenu();

  ipcMain.handle("get-version", () => app.getVersion());
  ipcMain.handle("get-api-url", () => `http://${BACKEND_HOST}:${BACKEND_PORT}`);
  ipcMain.handle("secure-store:set", (_event, payload) => {
    const { key, value } = payload || {};
    setSecureValue(key, value);
    return { ok: true };
  });
  ipcMain.handle("secure-store:get", (_event, payload) => {
    const { key } = payload || {};
    return { value: getSecureValue(key) };
  });
  ipcMain.handle("secure-store:delete", (_event, payload) => {
    const { key } = payload || {};
    deleteSecureValue(key);
    return { ok: true };
  });

  splashWindow = createSplashWindow();

  // Ensure data directory exists
  const dataDir = path.join(app.getPath("userData"), "platform_data");
  fs.mkdirSync(dataDir, { recursive: true });

  try {
    verifyStagedIntegrityOrThrow();

    // 1. Start backend
    backendProcess = startBackend();
    if (!backendProcess) return;

    log.info("Waiting for backend health check...");
    await waitForBackendHealth(45000);
    log.info("Backend is healthy.");

    // 2. Start dashboard
    dashboardProcess = startDashboard();
    if (!dashboardProcess) return;

    log.info("Waiting for dashboard to start...");
    await waitForService(DASHBOARD_PORT, "Dashboard", 60000);
    log.info("Dashboard is ready.");

    // 3. Open main window
    mainWindow = createMainWindow();
    mainWindow.loadURL(`http://${BACKEND_HOST}:${DASHBOARD_PORT}`);
    mainWindow.once("ready-to-show", () => {
      if (splashWindow) {
        splashWindow.close();
        splashWindow = null;
      }
      mainWindow.show();
      mainWindow.focus();
    });
  } catch (err) {
    log.error("Startup failed:", err);
    if (splashWindow) splashWindow.close();
    dialog.showErrorBox(`${APP_NAME} — Startup Error`, err.message);
    app.quit();
  }
});

app.on("before-quit", () => {
  isQuitting = true;
});

app.on("will-quit", () => {
  killChildProcesses();
});

app.on("window-all-closed", () => {
  if (process.platform !== "darwin") app.quit();
});

app.on("activate", () => {
  if (mainWindow) mainWindow.show();
});

function killChildProcesses() {
  if (dashboardProcess && !dashboardProcess.killed) {
    log.info("Killing dashboard process...");
    dashboardProcess.kill();
    dashboardProcess = null;
  }
  if (backendProcess && !backendProcess.killed) {
    log.info("Killing backend process...");
    backendProcess.kill();
    backendProcess = null;
  }
}

process.on("exit", killChildProcesses);
process.on("SIGTERM", () => { killChildProcesses(); process.exit(0); });
process.on("SIGINT", () => { killChildProcesses(); process.exit(0); });
