// F-310 AC8. Chrome stable's identity per platform. The version strings and
// sources are the plan's measurements: Linux prints
// "Google Chrome 151.0.7922.137" on stdout with a channel warning on stderr,
// Windows reads the PE ProductVersion because chrome.exe --version prints
// nothing there, and macOS reads CFBundleShortVersionString.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { chmod, mkdir, mkdtemp, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { chromeIdentity } from "./chrome-identity.mjs";

const version = "151.0.7922.137";
const sha = text => createHash("sha256").update(text).digest("hex");
const differs = { message: /^Chrome stable differs from the approved recording version/u };

async function scratch(body) {
  const directory = await mkdtemp(join(tmpdir(), "ocelli-f310-chrome-"));
  try { return await body(directory); } finally { await rm(directory, { recursive: true, force: true }); }
}

async function fakeChrome(directory, script) {
  const path = join(directory, "chrome");
  await writeFile(path, `#!/bin/sh\n${script}\n`);
  await chmod(path, 0o755);
  return path;
}

const warning = "echo 'Opening in existing browser session.' >&2";

test("linux reads the version from stdout and hashes the one ELF as both fields", () => scratch(async directory => {
  const body = `${warning}\n[ "$1" = --version ] && echo 'Google Chrome ${version} '`;
  const real = await fakeChrome(directory, body);
  const launcher = join(directory, "google-chrome");
  await symlink(real, launcher);
  const identity = await chromeIdentity(launcher, version, { platform: "linux" });
  const digest = sha(`#!/bin/sh\n${body}\n`);
  assert.deepEqual(identity, { chrome: version, chromeLauncherSha256: digest, chromeFrameworkSha256: digest,
    chromeIdentityPlatform: "linux" });
}));

test("linux refuses another version", () => scratch(async directory => {
  const launcher = await fakeChrome(directory, "echo 'Google Chrome 151.0.7922.138'");
  await assert.rejects(chromeIdentity(launcher, version, { platform: "linux" }), differs);
}));

test("linux refuses a longer version that shares the approved prefix", () => scratch(async directory => {
  const launcher = await fakeChrome(directory, `echo 'Google Chrome ${version}0'`);
  await assert.rejects(chromeIdentity(launcher, version, { platform: "linux" }), differs);
}));

test("linux never reads the version from stderr", () => scratch(async directory => {
  const launcher = await fakeChrome(directory, `echo 'Google Chrome ${version}' >&2`);
  await assert.rejects(chromeIdentity(launcher, version, { platform: "linux" }),
    { message: /^Chrome stable printed no parseable version on stdout/u });
}));

test("linux refuses unparseable output", () => scratch(async directory => {
  for (const line of [`Chromium ${version}`, `Google Chrome ${version} beta`, `Google Chrome ${version}\\nextra`]) {
    const launcher = await fakeChrome(directory, `printf '${line}\\n'`);
    await assert.rejects(chromeIdentity(launcher, version, { platform: "linux" }),
      { message: /^Chrome stable printed no parseable version on stdout/u }, line);
  }
}));

test("win32 reads ProductVersion and hashes <version>\\chrome.dll beside the launcher", () => scratch(async directory => {
  const launcher = join(directory, "chrome.exe");
  await writeFile(launcher, "launcher bytes");
  await mkdir(join(directory, version));
  await writeFile(join(directory, version, "chrome.dll"), "dll bytes");
  const calls = [];
  const exec = (file, args) => { calls.push([file, args]); return `${version}\r\n`; };
  const identity = await chromeIdentity(launcher, version, { platform: "win32", exec });
  assert.deepEqual(identity, { chrome: version, chromeLauncherSha256: sha("launcher bytes"),
    chromeFrameworkSha256: sha("dll bytes"), chromeIdentityPlatform: "win32" });
  assert.deepEqual(calls, [["powershell", ["-NoProfile", "-NonInteractive", "-Command",
    `(Get-Item -LiteralPath '${launcher}').VersionInfo.ProductVersion`]]]);
}));

test("win32 refuses another version and a missing chrome.dll", () => scratch(async directory => {
  const launcher = join(directory, "chrome.exe");
  await writeFile(launcher, "launcher bytes");
  await assert.rejects(chromeIdentity(launcher, version, { platform: "win32", exec: () => "151.0.7922.136\r\n" }),
    differs);
  await assert.rejects(chromeIdentity(launcher, version, { platform: "win32", exec: () => `${version}\r\n` }),
    { message: /^Chrome stable has no chrome\.dll for 151\.0\.7922\.137 beside its launcher/u });
}));

test("win32 quotes a launcher path for PowerShell", () => scratch(async directory => {
  const folder = join(directory, "it's");
  await mkdir(join(folder, version), { recursive: true });
  const launcher = join(folder, "chrome.exe");
  await writeFile(launcher, "launcher bytes");
  await writeFile(join(folder, version, "chrome.dll"), "dll bytes");
  let command;
  await chromeIdentity(launcher, version, { platform: "win32", exec: (_file, args) => { command = args.at(-1); return version; } });
  assert.equal(command, `(Get-Item -LiteralPath '${launcher.replaceAll("'", "''")}').VersionInfo.ProductVersion`);
}));

test("darwin keeps the Info.plist version and the framework binary", () => scratch(async directory => {
  const contents = join(directory, "Google Chrome.app", "Contents");
  const launcher = join(contents, "MacOS", "Google Chrome");
  const framework = join(contents, "Frameworks/Google Chrome Framework.framework/Versions/Current/Google Chrome Framework");
  await mkdir(join(contents, "MacOS"), { recursive: true });
  await mkdir(join(framework, ".."), { recursive: true });
  await writeFile(launcher, "mac launcher");
  await writeFile(framework, "mac framework");
  const calls = [];
  const exec = (file, args) => { calls.push([file, args]); return `${version}\n`; };
  const identity = await chromeIdentity(launcher, version, { platform: "darwin", exec });
  assert.deepEqual(identity, { chrome: version, chromeLauncherSha256: sha("mac launcher"),
    chromeFrameworkSha256: sha("mac framework"), chromeIdentityPlatform: "darwin" });
  assert.deepEqual(calls, [["/usr/libexec/PlistBuddy",
    ["-c", "Print :CFBundleShortVersionString", join(contents, "Info.plist")]]]);
  await assert.rejects(chromeIdentity(launcher, version, { platform: "darwin", exec: () => "150.0.1.2\n" }), differs);
}));

test("an approved version must be four numbers, and other platforms refuse by name", async () => {
  await assert.rejects(chromeIdentity("/bin/true", "151.0.7922", { platform: "linux" }),
    { message: "expected the approved Chrome stable version" });
  await assert.rejects(chromeIdentity("/bin/true", version, { platform: "freebsd" }),
    { message: "Chrome stable identity is not defined for platform freebsd" });
});
