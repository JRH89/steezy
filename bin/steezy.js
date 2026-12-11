#!/usr/bin/env node
"use strict";

const { spawnSync } = require("child_process");
const fs = require("fs");
const os = require("os");
const path = require("path");

function findNativeBinary() {
  const candidates = [
    path.join(__dirname, "steezy-native"),
    path.join(os.homedir(), ".cargo", "bin", "steezy"),
    path.join(os.homedir(), ".local", "bin", "steezy"),
  ];
  for (const c of candidates) {
    if (fs.existsSync(c)) return c;
  }
  const which = spawnSync("which", ["steezy"], { encoding: "utf8" });
  if (which.status === 0 && which.stdout) {
    const p = which.stdout.trim();
    if (p && fs.existsSync(p) && path.resolve(p) !== path.resolve(__filename)) {
      return p;
    }
  }
  return null;
}

function buildFromCargoIfAvailable() {
  const repoRoot = path.resolve(__dirname, "..");
  const cargoToml = path.join(repoRoot, "Cargo.toml");
  if (!fs.existsSync(cargoToml)) return null;

  const hasCargo = spawnSync("cargo", ["--version"], { stdio: "ignore" }).status === 0;
  if (!hasCargo) return null;

  console.error("steezy: building native binary with cargo...");
  const res = spawnSync("cargo", ["install", "--path", repoRoot, "--offline"], {
    stdio: "inherit",
  });
  if (res.status === 0) {
    const installed = path.join(os.homedir(), ".cargo", "bin", "steezy");
    if (fs.existsSync(installed)) return installed;
  }
  return null;
}

function main() {
  let bin = findNativeBinary() || buildFromCargoIfAvailable();
  if (!bin) {
    console.error(
      "steezy: native binary not found. Install Rust (https://rustup.rs) and run `cargo install --path .` or download a release binary."
    );
    process.exit(1);
  }

  const res = spawnSync(bin, process.argv.slice(2), { stdio: "inherit" });
  process.exit(res.status === null ? 1 : res.status);
}

main();
