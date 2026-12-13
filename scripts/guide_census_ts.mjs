#!/usr/bin/env node
// F-306. The TypeScript half of `scripts/guide_census.py`, which owns every
// refusal. This file reads and prints JSON and refuses nothing of its own.
//
// Two modes, both read only:
//
//   node scripts/guide_census_ts.mjs exports DTS...
//     Every name each declaration file exports, read through the compiler's
//     own module symbol so re-exports and type aliases resolve, with the
//     properties of every exported type and value, each mapped to the
//     exported type its value has, or null. A constant tuple of string
//     literals is listed by its values instead.
//
//   node scripts/guide_census_ts.mjs target SRC WRAPPER TYPE...
//     Every member access, in every non-test `.ts` and `.tsx` under SRC, on a
//     value whose type is declared inside one of the named type aliases of
//     the WRAPPER file, as a dotted path from the alias. Also every member
//     those aliases declare, and every cornerstone image loader scheme a
//     string in those files names. The program is built with `noEmit` and
//     nothing is written.

import { readdirSync, statSync } from "node:fs";
import { createRequire } from "node:module";
import { join, relative, resolve } from "node:path";

const require = createRequire(import.meta.url);
const ts = require("typescript");

const REACT_TYPES = resolve(new URL("..", import.meta.url).pathname, "node_modules/@types/react");
const SCHEMES = /\b(wadouri|wadors|dicomweb|dicomfile|http|https):/;
const LOADER_SCHEMES = new Set(["wadouri", "wadors", "dicomweb", "dicomfile"]);

function fail(message) {
  process.stderr.write(`${message}\n`);
  process.exit(2);
}

function exportsMode(files) {
  const program = ts.createProgram(files, {
    noEmit: true,
    skipLibCheck: true,
    target: ts.ScriptTarget.ES2022,
    module: ts.ModuleKind.NodeNext,
    moduleResolution: ts.ModuleResolutionKind.NodeNext,
    jsx: ts.JsxEmit.ReactJSX,
  });
  const checker = program.getTypeChecker();
  const out = {};
  for (const file of files) {
    const source = program.getSourceFile(file);
    if (!source) fail(`cannot read ${file}`);
    const moduleSymbol = checker.getSymbolAtLocation(source);
    if (!moduleSymbol) fail(`${file} is not a module`);
    const exported = checker.getExportsOfModule(moduleSymbol);
    // The symbol each exported name stands for, so a member's type can be
    // named by the export that declares it, whatever it is called there.
    const bySymbol = new Map();
    const resolve = (symbol) =>
      symbol.flags & ts.SymbolFlags.Alias ? checker.getAliasedSymbol(symbol) : symbol;
    for (const name of exported) {
      const target = resolve(name);
      if (!bySymbol.has(target)) bySymbol.set(target, name.getName());
    }
    // The exported type a member's value has, with null and undefined set
    // aside, or null when it is not one exported type.
    // The string values of a string literal or a union of them, else null.
    const literals = (type) => {
      const parts = type.isUnion() ? type.types : [type];
      return parts.length > 0 && parts.every((part) => part.isStringLiteral())
        ? parts.map((part) => part.value)
        : null;
    };
    const names = {};
    // A member whose type is a union of string literals is named
    // `Owner.member`, an entry whose members are its values, each marked
    // "literal", so a quoted value compared with it can be checked.
    const typeName = (property, owner) => {
      const type = checker.getNonNullableType(checker.getTypeOfSymbolAtLocation(property, source));
      const values = literals(type);
      if (values !== null) {
        const pseudo = `${owner}.${property.getName()}`;
        names[pseudo] = Object.fromEntries(values.map((value) => [value, "literal"]));
        return pseudo;
      }
      const symbol = type.aliasSymbol ?? type.getSymbol();
      return symbol ? (bySymbol.get(symbol) ?? null) : null;
    };
    for (const name of exported) {
      const symbol = resolve(name);
      const members = {};
      const add = (type) => {
        for (const property of checker.getPropertiesOfType(type)) {
          members[property.getName()] = typeName(property, name.getName());
        }
      };
      if (symbol.flags & (ts.SymbolFlags.Interface | ts.SymbolFlags.TypeAlias | ts.SymbolFlags.Class)) {
        const declared = checker.getDeclaredTypeOfSymbol(symbol);
        const values = literals(declared);
        if (values !== null) for (const value of values) members[value] = "literal";
        else add(declared);
      }
      if (symbol.flags & ts.SymbolFlags.Value && !(symbol.flags & ts.SymbolFlags.Function)) {
        const valueType = checker.getTypeOfSymbolAtLocation(symbol, source);
        // A constant tuple of string literals, such as `OCELLI_EVENTS`, is
        // listed by its values, so a quoted event name can be checked.
        const elements = checker.isTupleType(valueType) ? checker.getTypeArguments(valueType) : [];
        if (elements.length > 0 && elements.every((element) => element.isStringLiteral())) {
          for (const element of elements) members[element.value] = null;
        } else {
          add(valueType);
        }
      }
      names[name.getName()] = members;
    }
    out[file] = names;
  }
  process.stdout.write(`${JSON.stringify(out)}\n`);
}

function isTestPath(rel) {
  return /\.test\.tsx?$/.test(rel) || rel.split("/").includes("test");
}

function sources(root) {
  const found = [];
  const walk = (dir) => {
    for (const name of readdirSync(dir).sort()) {
      if (name === "node_modules") continue;
      const path = join(dir, name);
      if (statSync(path).isDirectory()) walk(path);
      else if (/\.tsx?$/.test(name) && !name.endsWith(".d.ts")) found.push(path);
    }
  };
  walk(root);
  return found;
}

function targetMode(srcArg, wrapperArg, typeNames) {
  const src = resolve(srcArg);
  const wrapper = resolve(src, wrapperArg);
  const all = sources(src).filter((path) => !isTestPath(relative(src, path)));
  if (!all.includes(wrapper)) fail(`${wrapperArg} is not a non-test source under ${srcArg}`);
  const program = ts.createProgram(all, {
    noEmit: true,
    skipLibCheck: true,
    noResolve: false,
    target: ts.ScriptTarget.ES2022,
    module: ts.ModuleKind.ESNext,
    moduleResolution: ts.ModuleResolutionKind.Bundler,
    jsx: ts.JsxEmit.ReactJSX,
    strict: true,
    types: [],
    baseUrl: resolve(src, ".."),
    // The target is read without its own install, so React's declarations
    // come from this workspace. Without them every `useRef` value is `any`
    // and the calls made through `cs.current` are not seen.
    paths: {
      "@/*": ["./src/*"],
      react: [REACT_TYPES],
      "react/jsx-runtime": [join(REACT_TYPES, "jsx-runtime.d.ts")],
    },
  });
  const checker = program.getTypeChecker();
  const wrapperSource = program.getSourceFile(wrapper);
  if (!wrapperSource) fail(`cannot read ${wrapperArg}`);

  const aliases = new Map();
  for (const statement of wrapperSource.statements) {
    if (ts.isTypeAliasDeclaration(statement) && typeNames.includes(statement.name.text)) {
      aliases.set(statement.name.text, statement);
    }
  }
  for (const name of typeNames) {
    if (!aliases.has(name)) fail(`${wrapperArg} declares no type alias ${name}`);
  }

  // The dotted path of a type-literal node inside a tracked alias, or null.
  const pathOf = (node) => {
    const names = [];
    let at = node;
    while (at && at !== wrapperSource) {
      if (ts.isTypeAliasDeclaration(at)) {
        return aliases.get(at.name.text) === at ? [at.name.text, ...names.reverse()].join(".") : null;
      }
      if ((ts.isPropertySignature(at) || ts.isMethodSignature(at)) && at.name && ts.isIdentifier(at.name)) {
        names.push(at.name.text);
      }
      at = at.parent;
    }
    return null;
  };

  const declared = new Set();
  const visitDeclared = (node) => {
    if ((ts.isPropertySignature(node) || ts.isMethodSignature(node)) && node.name && ts.isIdentifier(node.name)) {
      const owner = pathOf(node.parent);
      if (owner !== null) declared.add(`${owner}.${node.name.text}`);
    }
    ts.forEachChild(node, visitDeclared);
  };
  for (const alias of aliases.values()) visitDeclared(alias);

  // The tracked path of an expression's type, or null.
  const trackedType = (expression) => {
    const type = checker.getNonNullableType(checker.getTypeAtLocation(expression));
    const candidates = type.isUnion() || type.isIntersection() ? type.types : [type];
    for (const candidate of candidates) {
      for (const declaration of candidate.getSymbol()?.getDeclarations() ?? []) {
        if (declaration.getSourceFile() !== wrapperSource) continue;
        const path = pathOf(declaration);
        if (path !== null) return path;
      }
    }
    return null;
  };

  const accesses = [];
  const schemes = [];
  for (const source of program.getSourceFiles()) {
    if (!all.includes(resolve(source.fileName))) continue;
    const rel = relative(src, resolve(source.fileName));
    const visit = (node) => {
      let owner = null;
      let member = null;
      if (ts.isPropertyAccessExpression(node)) {
        owner = trackedType(node.expression);
        member = node.name.text;
      } else if (ts.isElementAccessExpression(node) && ts.isStringLiteralLike(node.argumentExpression)) {
        owner = trackedType(node.expression);
        member = node.argumentExpression.text;
      } else if (
        (ts.isPropertyAssignment(node) || ts.isShorthandPropertyAssignment(node)) &&
        ts.isObjectLiteralExpression(node.parent) &&
        node.name &&
        ts.isIdentifier(node.name)
      ) {
        const contextual = checker.getContextualType(node.parent);
        if (contextual) {
          const type = checker.getNonNullableType(contextual);
          for (const candidate of type.isUnion() || type.isIntersection() ? type.types : [type]) {
            for (const declaration of candidate.getSymbol()?.getDeclarations() ?? []) {
              if (declaration.getSourceFile() !== wrapperSource) continue;
              const path = pathOf(declaration);
              if (path !== null) owner = path;
            }
          }
        }
        member = node.name.text;
      }
      if (owner !== null && member !== null) {
        const { line } = source.getLineAndCharacterOfPosition(node.getStart(source));
        accesses.push({ path: `${owner}.${member}`, site: `${rel}:${line + 1}` });
      }
      if (ts.isStringLiteralLike(node) || ts.isTemplateHead(node) || ts.isTemplateMiddle(node) || ts.isTemplateTail(node)) {
        const match = SCHEMES.exec(node.text);
        if (match && LOADER_SCHEMES.has(match[1])) {
          const { line } = source.getLineAndCharacterOfPosition(node.getStart(source));
          schemes.push({ scheme: `${match[1]}:`, site: `${rel}:${line + 1}` });
        }
      }
      ts.forEachChild(node, visit);
    };
    visit(source);
  }
  process.stdout.write(
    `${JSON.stringify({ files: all.map((path) => relative(src, path)), declared: [...declared].sort(), accesses, schemes })}\n`,
  );
}

const [mode, ...rest] = process.argv.slice(2);
if (mode === "exports" && rest.length > 0) exportsMode(rest);
else if (mode === "target" && rest.length >= 3) targetMode(rest[0], rest[1], rest.slice(2));
else fail("usage: guide_census_ts.mjs exports DTS... | target SRC WRAPPER TYPE...");
