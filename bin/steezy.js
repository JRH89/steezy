#!/usr/bin/env node
"use strict";

const { spawnSync } = require("child_process");
const fs = require("fs");
const https = require("https");
const os = require("os");
const path = require("path");

function getReleaseArtifact() {
  const plat = process.platform;
  const arch = process.arch;
  if (plat === "linux" && arch === "x64") return "steezy-linux-x86_64";
  if (plat === "darwin" && arch === "arm64") return "steezy-macos-arm64";
  if (plat === "darwin" && arch === "x64") return "steezy-macos-x86_64";
  if (plat === "win32" && arch === "x64") return "steezy-windows-x86_64.exe";
  return null;
}

function findNativeBinary() {
  const ext = process.platform === "win32" ? ".exe" : "";
  const candidates = [
    path.join(__dirname, `steezy-native${ext}`),
    path.join(os.homedir(), ".cargo", "bin", `steezy${ext}`),
    path.join(os.homedir(), ".local", "bin", `steezy${ext}`),
  ];
  for (const c of candidates) {
    if (fs.existsSync(c)) return c;
  }
  return null;
}

function downloadFile(url, dest) {
  return new Promise((resolve, reject) => {
    https
      .get(url, { headers: { "User-Agent": "steezy-npm" } }, (res) => {
        if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location) {
          return downloadFile(res.headers.location, dest).then(resolve, reject);
        }
        if (res.statusCode !== 200) {
          return reject(new Error(`HTTP ${res.statusCode} downloading ${url}`));
        }
        const file = fs.createWriteStream(dest);
        res.pipe(file);
        file.on("finish", () => {
          file.close(() => {
            if (process.platform !== "win32") fs.chmodSync(dest, 0o755);
            resolve(dest);
          });
        });
      })
      .on("error", reject);
  });
}

async function main() {
  let bin = findNativeBinary();
  if (!bin) {
    const artifact = getReleaseArtifact();
    if (artifact) {
      const ext = process.platform === "win32" ? ".exe" : "";
      const dest = path.join(__dirname, `steezy-native${ext}`);
      const url = `https://github.com/JRH89/steezy/releases/latest/download/${artifact}`;
      console.error(`steezy: downloading ${artifact}...`);
      try {
        bin = await downloadFile(url, dest);
      } catch (err) {
        console.error(`steezy: download failed (${err.message}).`);
      }
    }
  }

  if (!bin) {
    console.error(
      "steezy: native binary not found. Install Rust and run `cargo install --git https://github.com/JRH89/steezy`."
    );
    process.exit(1);
  }

  const res = spawnSync(bin, process.argv.slice(2), { stdio: "inherit" });
  process.exit(res.status === null ? 1 : res.status);
}

main();
