// Types for the package tests. The package has no @types/node dependency.
// F-100 reads a fixture with readFileSync. The wasm boundary test reads the
// built module and resolves its path. F-103 lists the package sources.

declare module "node:child_process" {
  export function spawnSync(
    command: string,
    args: readonly string[],
    options: { encoding: "utf8" },
  ): { status: number | null; stderr: string };
}

declare module "node:fs" {
  export function mkdirSync(path: string, options: { recursive: true }): string | undefined;
  export function mkdtempSync(prefix: string): string;
  export function readFileSync(path: string, encoding: "utf8"): string;
  export function readdirSync(path: string): string[];
  export function rmSync(path: string, options: { recursive: true; force: true }): void;
  export function writeFileSync(path: string, content: string): void;
}

declare module "node:fs/promises" {
  export function readFile(path: string): Promise<Uint8Array>;
}

declare module "node:os" {
  export function tmpdir(): string;
}

declare module "node:path" {
  export function dirname(path: string): string;
  export function join(...parts: string[]): string;
  export function resolve(...parts: string[]): string;
}

declare module "node:url" {
  export function fileURLToPath(url: string | URL): string;
  export function pathToFileURL(path: string): URL;
}

declare module "node:vm" {
  export function runInNewContext(code: string, context: Record<string, unknown>): unknown;
}

declare module "node:process" {
  export const execPath: string;
  export const env: Record<string, string | undefined>;
}
