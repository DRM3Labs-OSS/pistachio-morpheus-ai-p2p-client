#!/usr/bin/env npx tsx
/**
 * Release management helper for Pistachio.
 *
 * Updates version numbers across Cargo.toml and ui/package.json, verifies
 * CHANGELOG.md contains the target release section, runs local fmt/check/UI
 * tests, and prints the exact git tag + push commands that trigger
 * `.github/workflows/release.yml` (macOS .dmg/.zip + Linux/macOS CLI binaries).
 *
 * Usage:
 *   npx tsx scripts/release.ts 1.0.0 [--tag]
 */

import { execSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";

const rootDir = resolve(import.meta.dirname, "..");

function run(cmd: string, cwd = rootDir): void {
  console.log(`\n$ ${cmd}`);
  execSync(cmd, { cwd, stdio: "inherit" });
}

function updateCargoToml(version: string): void {
  const path = resolve(rootDir, "Cargo.toml");
  const raw = readFileSync(path, "utf8");
  const updated = raw.replace(
    /^(name = "pistachio"\nversion = ")[^"]+(")/m,
    `$1${version}$2`,
  );
  if (raw === updated && !raw.includes(`version = "${version}"`)) {
    throw new Error("Could not locate package version in Cargo.toml");
  }
  writeFileSync(path, updated, "utf8");
}

function updateUiPackageJson(version: string): void {
  const path = resolve(rootDir, "ui/package.json");
  const pkg = JSON.parse(readFileSync(path, "utf8")) as { version: string };
  pkg.version = version;
  writeFileSync(path, `${JSON.stringify(pkg, null, 2)}\n`, "utf8");
}

function assertChangelogEntry(version: string): void {
  const changelog = readFileSync(resolve(rootDir, "CHANGELOG.md"), "utf8");
  if (!changelog.includes(`## v${version}`)) {
    throw new Error(
      `CHANGELOG.md is missing a "## v${version}" section. Add release notes first.`,
    );
  }
}

function main(): void {
  const args = process.argv.slice(2);
  const version = args.find((a) => !a.startsWith("-"));
  const shouldTag = args.includes("--tag");

  if (!version || !/^\d+\.\d+\.\d+(-[a-zA-Z0-9.]+)?$/.test(version)) {
    console.error("Usage: npx tsx scripts/release.ts <semver> [--tag]");
    process.exit(1);
  }

  console.log(`Preparing Pistachio release v${version}...`);
  assertChangelogEntry(version);
  updateCargoToml(version);
  updateUiPackageJson(version);

  // Sync Cargo.lock and run full local verification.
  run("cargo fmt --all --check");
  run("cargo check --all-targets");
  run("npm test", resolve(rootDir, "ui"));
  run("npm run build", resolve(rootDir, "ui"));

  const tag = `v${version}`;
  if (shouldTag) {
    run(`git add Cargo.toml Cargo.lock ui/package.json CHANGELOG.md`);
    run(`git commit -m "Release ${tag}"`);
    run(`git tag -a ${tag} -m "Pistachio ${tag}"`);
    console.log(`\nCreated release commit and tag ${tag}. Push with:`);
    console.log(`  git push origin main ${tag}`);
  } else {
    console.log(`\nRelease v${version} verified locally.`);
    console.log("Next steps:");
    console.log(`  git add -A && git commit -m "Release ${tag}"`);
    console.log(`  git tag -a ${tag} -m "Pistachio ${tag}"`);
    console.log(`  git push origin main ${tag}`);
  }
}

main();
