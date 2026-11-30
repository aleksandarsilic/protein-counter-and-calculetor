// Fails the build when a store build would ship a broken configuration.
//
// A packaged app has no way to recover from these mistakes at runtime:
// the device has no localhost server, and the legal pages have to name a real
// operator. Catching them here turns a silent store rejection into a build
// error on the developer's machine.
//
// Usage: node scripts/assert-native-env.mjs

import { readFileSync, existsSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const MODE = process.env.MODE || process.env.NODE_ENV || "production";

// Vite's own priority: the more specific file wins, and a real environment
// variable always beats every file.
const FILES = [
  `.env.${MODE}.local`,
  `.env.${MODE}`,
  ".env.local",
  ".env",
];

function parseEnvFile(path) {
  const out = {};
  if (!existsSync(path)) return out;
  for (const rawLine of readFileSync(path, "utf8").split(/\r?\n/)) {
    const line = rawLine.trim();
    if (!line || line.startsWith("#")) continue;
    const eq = line.indexOf("=");
    if (eq === -1) continue;
    const key = line.slice(0, eq).trim();
    if (!key) continue;
    let value = line.slice(eq + 1).trim();
    if (
      (value.startsWith('"') && value.endsWith('"') && value.length > 1) ||
      (value.startsWith("'") && value.endsWith("'") && value.length > 1)
    ) {
      value = value.slice(1, -1);
    }
    out[key] = value;
  }
  return out;
}

const fileEnv = {};
for (const file of FILES) {
  Object.assign(fileEnv, parseEnvFile(join(ROOT, file)));
}

function read(key) {
  const fromProcess = process.env[key];
  if (fromProcess !== undefined && fromProcess !== "") return fromProcess.trim();
  const fromFile = fileEnv[key];
  if (fromFile !== undefined) return fromFile.trim();
  return "";
}

const problems = [];
const warnings = [];

// ---- API base URL ------------------------------------------------------------

const apiUrl = read("VITE_API_URL");
if (!apiUrl) {
  problems.push(
    "VITE_API_URL is not set.\n" +
      "  The packaged app is loaded from disk, so it has no origin of its own and\n" +
      "  must be told where the API lives. Set it to the absolute https address of\n" +
      "  your deployed server, e.g. VITE_API_URL=https://your-domain.example/api\n" +
      "  (put it in .env.local or export it in the shell).",
  );
} else if (!/^https:\/\//i.test(apiUrl)) {
  problems.push(
    `VITE_API_URL must use https, but it is "${apiUrl}".\n` +
      "  Both stores block cleartext traffic, and the server refuses it too.",
  );
} else if (/(^|\/\/)(localhost|127\.0\.0\.1|10\.0\.2\.2)(:|\/|$)/i.test(apiUrl)) {
  problems.push(
    `VITE_API_URL points at a local address ("${apiUrl}").\n` +
      "  A device cannot reach the machine that built it. Use the public https\n" +
      "  address of your deployed server.",
  );
}

// ---- Operator details --------------------------------------------------------

const REQUIRED_LEGAL = [
  ["VITE_LEGAL_NAME", "the legal name of the person or company that publishes the app"],
  ["VITE_LEGAL_DOMAIN", "the domain that serves the app and the API"],
  ["VITE_LEGAL_EMAIL", "the address that store reviewers and users contact"],
];

for (const [key, what] of REQUIRED_LEGAL) {
  if (!read(key)) {
    problems.push(`${key} is not set. The legal pages need ${what}.`);
  }
}

const PLACEHOLDER = /(\[your|your[-_ ]?(domain|email|name|address|country)|example\.com|todo|changeme|xxx)/i;
for (const [key] of REQUIRED_LEGAL) {
  const value = read(key);
  if (value && PLACEHOLDER.test(value)) {
    problems.push(`${key} still holds a placeholder ("${value}"). Replace it with the real value.`);
  }
}

for (const [key, what] of [
  ["VITE_LEGAL_COUNTRY", "country of establishment (imprint page)"],
  ["VITE_LEGAL_ADDRESS", "full business address (imprint page)"],
]) {
  if (!read(key)) {
    warnings.push(`${key} is not set. Without ${what} the imprint page stays incomplete.`);
  }
}

// ---- Report ------------------------------------------------------------------

if (problems.length > 0) {
  console.error("\nCannot build the native app:\n");
  for (const problem of problems) {
    console.error(`  - ${problem}`);
  }
  console.error("\nSee .env.example for the full list of settings.\n");
  process.exit(1);
}

if (warnings.length > 0) {
  console.warn("\nBuilding the native app with warnings:\n");
  for (const warning of warnings) {
    console.warn(`  - ${warning}`);
  }
  console.warn("");
}

console.log(`Native build configuration OK (API: ${apiUrl}).`);
