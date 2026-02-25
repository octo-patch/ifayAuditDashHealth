/**
 * stage.js — Copies built artifacts into desktop/staged/ for electron-builder.
 *
 * Layout after staging:
 *   staged/
 *     backend/
 *       ifay_platform.exe     (or ifay_platform on unix)
 *     dashboard/
 *       server.js             (Next.js standalone entry)
 *       .next/                (static assets, pages, etc.)
 *       public/               (static public files)
 *       node_modules/         (minimal subset)
 */

"use strict";

const fs = require("fs");
const path = require("path");
const crypto = require("crypto");

const ROOT = path.resolve(__dirname, "..", "..");
const DESKTOP = path.resolve(__dirname, "..");
const STAGED = path.join(DESKTOP, "staged");

// ── Helpers ──────────────────────────────────────────────────────────────────
function rmrf(dir) {
  if (fs.existsSync(dir)) fs.rmSync(dir, { recursive: true, force: true });
}

function mkdirp(dir) {
  fs.mkdirSync(dir, { recursive: true });
}

function copyRecursive(src, dest) {
  if (!fs.existsSync(src)) {
    console.error(`  [SKIP] Source not found: ${src}`);
    return;
  }
  const stat = fs.statSync(src);
  if (stat.isDirectory()) {
    mkdirp(dest);
    for (const entry of fs.readdirSync(src)) {
      copyRecursive(path.join(src, entry), path.join(dest, entry));
    }
  } else {
    mkdirp(path.dirname(dest));
    fs.copyFileSync(src, dest);
  }
}

function sha256File(filePath) {
  const hasher = crypto.createHash("sha256");
  hasher.update(fs.readFileSync(filePath));
  return hasher.digest("hex");
}

function writeIntegrityManifest() {
  const criticalFiles = [];

  const backendFiles = fs.readdirSync(backendDest)
    .filter((entry) => fs.statSync(path.join(backendDest, entry)).isFile())
    .sort();
  for (const fileName of backendFiles) {
    criticalFiles.push(path.join("backend", fileName).replace(/\\/g, "/"));
  }

  const dashboardCritical = [
    path.join("dashboard", "server.js"),
    path.join("dashboard", "package.json"),
  ];
  for (const relativePath of dashboardCritical) {
    const absolutePath = path.join(STAGED, relativePath);
    if (fs.existsSync(absolutePath)) {
      criticalFiles.push(relativePath.replace(/\\/g, "/"));
    }
  }

  const files = criticalFiles.map((relativePath) => {
    const absolutePath = path.join(STAGED, relativePath);
    return {
      path: relativePath,
      sha256: sha256File(absolutePath),
      size_bytes: fs.statSync(absolutePath).size,
    };
  });

  const manifest = {
    generated_at_ms: Date.now(),
    staging_version: 1,
    files,
  };
  fs.writeFileSync(
    path.join(STAGED, "integrity-manifest.json"),
    JSON.stringify(manifest, null, 2),
    "utf8"
  );
  console.log(`  Wrote integrity manifest with ${files.length} entries.`);
}

// ── Clean ────────────────────────────────────────────────────────────────────
console.log("Cleaning staged/...");
rmrf(STAGED);
mkdirp(STAGED);

// ── Stage backend ────────────────────────────────────────────────────────────
console.log("Staging Rust backend...");
const backendDest = path.join(STAGED, "backend");
mkdirp(backendDest);

const isWin = process.platform === "win32";
const binaryName = isWin ? "ifay_platform.exe" : "ifay_platform";
const binarySrc = path.join(ROOT, "kernel_rust", "target", "release", binaryName);

if (!fs.existsSync(binarySrc)) {
  console.error(`ERROR: Backend binary not found at ${binarySrc}`);
  console.error("Run 'cargo build --release --bin ifay_platform' in kernel_rust/ first.");
  process.exit(1);
}

fs.copyFileSync(binarySrc, path.join(backendDest, binaryName));
if (!isWin) fs.chmodSync(path.join(backendDest, binaryName), 0o755);
console.log(`  Copied ${binaryName}`);

// Copy all required companion DLLs/shared libs from the release directory.
// ifay_platform.exe → ifay_ffi.dll → c10.dll, torch_cpu.dll, etc.
const releaseDir = path.join(ROOT, "kernel_rust", "target", "release");
const requiredLibs = isWin
  ? ["ifay_ffi.dll", "c10.dll", "torch_cpu.dll", "torch.dll", "torch_global_deps.dll",
     "libiomp5md.dll", "libiompstubs5md.dll", "shm.dll", "uv.dll"]
  : process.platform === "darwin"
  ? ["libifay_ffi.dylib"]
  : ["libifay_ffi.so"];

for (const lib of requiredLibs) {
  const src = path.join(releaseDir, lib);
  if (fs.existsSync(src)) {
    fs.copyFileSync(src, path.join(backendDest, lib));
    const sizeMB = (fs.statSync(src).size / (1024 * 1024)).toFixed(1);
    console.log(`  Copied ${lib} (${sizeMB}MB)`);
  }
}

// ── Stage dashboard ──────────────────────────────────────────────────────────
console.log("Staging Next.js dashboard...");
const dashboardRoot = path.join(
  ROOT,
  "kernel_rust",
  "src",
  "bin",
  "ifay_platform",
  "free-nextjs-admin-dashboard-main",
  "free-nextjs-admin-dashboard-main"
);
const standaloneSrc = path.join(dashboardRoot, ".next", "standalone");
const dashboardDest = path.join(STAGED, "dashboard");

if (!fs.existsSync(standaloneSrc)) {
  console.error(`ERROR: Next.js standalone output not found at ${standaloneSrc}`);
  console.error("Run 'npm run build' in the dashboard directory first (with output: 'standalone' in next.config).");
  process.exit(1);
}

// Copy the standalone server
copyRecursive(standaloneSrc, dashboardDest);

// Copy static assets (.next/static → dashboard/.next/static)
const staticSrc = path.join(dashboardRoot, ".next", "static");
const staticDest = path.join(dashboardDest, ".next", "static");
if (fs.existsSync(staticSrc)) {
  console.log("  Copying .next/static...");
  copyRecursive(staticSrc, staticDest);
}

// Copy public/ assets
const publicSrc = path.join(dashboardRoot, "public");
const publicDest = path.join(dashboardDest, "public");
if (fs.existsSync(publicSrc)) {
  console.log("  Copying public/...");
  copyRecursive(publicSrc, publicDest);
}

console.log("  Dashboard staged.");
writeIntegrityManifest();

// ── Summary ──────────────────────────────────────────────────────────────────
console.log("\nStaging complete. Contents:");
function listTree(dir, prefix = "  ") {
  const entries = fs.readdirSync(dir);
  for (const entry of entries.slice(0, 30)) {
    const full = path.join(dir, entry);
    const stat = fs.statSync(full);
    if (stat.isDirectory()) {
      console.log(`${prefix}${entry}/`);
      if (prefix.length < 8) listTree(full, prefix + "  ");
    } else {
      const size = stat.size > 1024 * 1024
        ? `${(stat.size / (1024 * 1024)).toFixed(1)}MB`
        : `${(stat.size / 1024).toFixed(0)}KB`;
      console.log(`${prefix}${entry}  (${size})`);
    }
  }
  if (entries.length > 30) console.log(`${prefix}... and ${entries.length - 30} more`);
}
listTree(STAGED);
