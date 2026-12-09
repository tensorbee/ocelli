// F-310. The approved Chrome stable identity, per platform. It used to live
// in launch-native-preflight.mjs and run only beside the native Scrubber.
// It runs for both equipped profiles now, so the approved version stays a
// checked requirement on a host with no native video backend.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { constants, createReadStream } from "node:fs";
import { access, readFile, realpath } from "node:fs/promises";
import { createRequire } from "node:module";
import { dirname, isAbsolute, join } from "node:path";
import { pathToFileURL } from "node:url";

const chromeRelease = /^\d+\.\d+\.\d+\.\d+$/u;
const linuxVersion = /^Google Chrome (\d+\.\d+\.\d+\.\d+)\s*$/u;
const differs = "Chrome stable differs from the approved recording version";

async function fileHash(path) {
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(path)) hash.update(chunk);
  return hash.digest("hex");
}

// Returns the version and the two executable digests. `platform` and `exec`
// are parameters so the darwin and win32 branches can be tested on any host.
export async function chromeIdentity(launcher, chromeVersion, { platform = process.platform, exec = execFileSync } = {}) {
  assert.match(chromeVersion, chromeRelease, "expected the approved Chrome stable version");
  let installed;
  let framework;
  if (platform === "darwin") {
    const contents = dirname(dirname(launcher));
    const info = join(contents, "Info.plist");
    installed = exec("/usr/libexec/PlistBuddy", ["-c", "Print :CFBundleShortVersionString", info],
      { encoding: "utf8" }).trim();
    assert.equal(installed, chromeVersion, differs);
    framework = join(contents, "Frameworks/Google Chrome Framework.framework/Versions/Current/Google Chrome Framework");
  } else if (platform === "linux") {
    // stdout only. Chrome prints a channel warning on stderr, and a version
    // found there would be one nothing asked for.
    const stdout = exec(launcher, ["--version"], { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
    const match = linuxVersion.exec(stdout);
    assert(match, `Chrome stable printed no parseable version on stdout: ${JSON.stringify(stdout)}`);
    installed = match[1];
    assert.equal(installed, chromeVersion, differs);
    // Linux Chrome is one ELF, so the framework field hashes the launcher's
    // real file.
    framework = await realpath(launcher);
  } else if (platform === "win32") {
    // chrome.exe --version prints nothing on Windows, so the version comes
    // from the PE resource.
    const quoted = launcher.replaceAll("'", "''");
    installed = String(exec("powershell", ["-NoProfile", "-NonInteractive", "-Command",
      `(Get-Item -LiteralPath '${quoted}').VersionInfo.ProductVersion`],
    { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] })).trim();
    assert.equal(installed, chromeVersion, differs);
    framework = join(dirname(launcher), installed, "chrome.dll");
    await access(framework).catch(error => {
      throw new Error(`Chrome stable has no chrome.dll for ${installed} beside its launcher`, { cause: error });
    });
  } else {
    throw new Error(`Chrome stable identity is not defined for platform ${platform}`);
  }
  const [chromeLauncherSha256, chromeFrameworkSha256] = await Promise.all([fileHash(launcher), fileHash(framework)]);
  return { chrome: installed, chromeLauncherSha256, chromeFrameworkSha256, chromeIdentityPlatform: platform };
}

function lockVersion(lock, packageName) {
  const root = lock.packages?.[""];
  const version = root?.dependencies?.[packageName] ?? root?.devDependencies?.[packageName];
  assert.match(version, /^\d+\.\d+\.\d+$/u, `expected an exact locked ${packageName} version`);
  assert.equal(lock.packages[`node_modules/${packageName}`]?.version, version);
  return version;
}

// The locked Playwright resolves the Chrome stable launcher, and the
// identity above names what it resolved.
export async function browserIdentity(repo, chromeVersion) {
  const benchLockPath = join(repo, "tools/bench/package-lock.json");
  const oracleLockPath = join(repo, "tools/oracle/package-lock.json");
  const [benchLock, oracleLock] = await Promise.all([benchLockPath, oracleLockPath]
    .map(async path => JSON.parse(await readFile(path, "utf8"))));
  const playwright = lockVersion(benchLock, "playwright");
  assert.equal(lockVersion(oracleLock, "playwright"), playwright);
  const require = createRequire(join(repo, "tools/bench/package.json"));
  assert.equal(require("playwright/package.json").version, playwright, "installed Playwright differs from the lock");
  const core = benchLock.packages["node_modules/playwright-core"]?.version;
  assert.equal(benchLock.packages["node_modules/playwright"].dependencies["playwright-core"], core);
  assert.equal(oracleLock.packages["node_modules/playwright-core"]?.version, core);
  assert.equal(require("playwright-core/package.json").version, core, "installed Playwright Core differs from the lock");
  const { registry } = require("playwright-core/lib/coreBundle");
  const launcher = registry.registry.findExecutable("chrome").executablePath("javascript");
  assert(launcher && isAbsolute(launcher), "the locked Playwright Chrome channel cannot be resolved");
  await access(launcher, constants.X_OK);
  return { playwright, ...await chromeIdentity(launcher, chromeVersion) };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [repoFlag, repo, versionFlag, chromeVersion, ...extra] = process.argv.slice(2);
  if (repoFlag !== "--repo" || !repo || versionFlag !== "--chrome-version" || !chromeVersion || extra.length) {
    process.stderr.write("usage: node chrome-identity.mjs --repo REPO --chrome-version VERSION\n");
    process.exit(2);
  }
  process.stdout.write(JSON.stringify(await browserIdentity(repo, chromeVersion)) + "\n");
}
