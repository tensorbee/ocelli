// Narrow Node declarations for the actual-inline-page CPU controls.
declare module "node:fs" {
  export function readFileSync(path: URL, encoding: "utf8"): string;
}
declare module "node:vm" {
  export function createContext(initial: Record<string, unknown>): Record<string, unknown>;
  export function runInContext(source: string, context: Record<string, unknown>): unknown;
}

declare module "jsdom" {
  export class JSDOM {
    constructor(source: string);
    readonly window: { readonly document: Document };
  }
}
