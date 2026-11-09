// ts_split_helper.mjs — AST oracle for tools/split_oversized_files.py
//
// Usage:  node ts_split_helper.mjs scan <absolute-file-path>
//
// Prints a JSON document describing the file's top-level statements so the
// Python orchestrator never has to guess where declarations start/end.
// Uses the typescript package already installed in the target package's
// node_modules (found by walking upwards from the file). Exits non-zero on any
// failure — callers must treat that as "file cannot be safely split".

import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';

const [mode, file] = [process.argv[2], process.argv[3]];

if (mode !== 'scan' || !file) {
  console.error('usage: node ts_split_helper.mjs scan <abs-file>');
  process.exit(2);
}

// ---- locate the typescript package installed for this file ----------
function findTypescript(start) {
  let d = path.dirname(start);
  for (;;) {
    const t = path.join(d, 'node_modules', 'typescript');
    if (fs.existsSync(path.join(t, 'package.json'))) return t;
    const parent = path.dirname(d);
    if (parent === d) return null;
    d = parent;
  }
}

const tsPath = findTypescript(path.resolve(file));
if (!tsPath) {
  console.error(`typescript not found in node_modules walking up from ${file}`);
  process.exit(3);
}
const require = createRequire(path.join(tsPath, 'package.json'));
const ts = require(tsPath);

const abs = path.resolve(file);
const ext = path.extname(abs);
const kind = ext === '.tsx' ? ts.ScriptKind.TSX
  : ext === '.d.ts' ? ts.ScriptKind.TS
  : ext === '.jsx' ? ts.ScriptKind.TSX
  : ts.ScriptKind.TS;

const text = fs.readFileSync(abs, 'utf8');
const sf = ts.createSourceFile(abs, text, ts.ScriptTarget.Latest, true, kind);
if (sf.parseDiagnostics && sf.parseDiagnostics.length) {
  const first = sf.parseDiagnostics[0];
  const pos = sf.getLineAndCharacterOfPosition(first.start ?? 0);
  console.error(`TS parse error at ${abs}:${pos.line + 1}:${pos.character + 1}: ${ts.flattenDiagnosticMessageText(first.messageText, ' ')}`);
  process.exit(4);
}

const lines = text.split('\n');
function lc(pos) {
  const p = sf.getLineAndCharacterOfPosition(pos);
  return { line: p.line + 1, char: p.character + 1 };
}
function range(node) {
  return { start: lc(node.getStart(sf)), end: lc(node.getEnd()) };
}
function hasModifier(node, m) {
  return !!(node.modifiers && node.modifiers.some((mm) => mm.kind === m));
}
const { ExportKeyword, DefaultKeyword } = ts.SyntaxKind;

function exportedNamesOfStatement(stmt) {
  const names = [];
  const isExport = hasModifier(stmt, ExportKeyword);
  const isDefault = hasModifier(stmt, DefaultKeyword);
  const kindName = ts.SyntaxKind[stmt.kind];
  const kindLower = kindName.toLowerCase();

  if (ts.isVariableStatement(stmt)) {
    for (const decl of stmt.declarationList.declarations) {
      const collect = (n) => {
        if (ts.isIdentifier(n)) names.push({ name: n.text, isType: false });
        else if (ts.isObjectBindingPattern(n) || ts.isArrayBindingPattern(n)) {
          for (const el of n.elements || []) {
            if (el.name) collect(el.name);
          }
        }
      };
      collect(decl.name);
    }
    return { names, isExport, isDefault, isType: false, kind: 'variable' };
  }
  if (ts.isFunctionDeclaration(stmt) || ts.isClassDeclaration(stmt) ||
      ts.isInterfaceDeclaration(stmt) || ts.isTypeAliasDeclaration(stmt) ||
      ts.isEnumDeclaration(stmt) || ts.isModuleDeclaration(stmt)) {
    const isType = ts.isInterfaceDeclaration(stmt) || ts.isTypeAliasDeclaration(stmt);
    const name = stmt.name ? stmt.name.text : null;
    if (name) names.push({ name, isType });
    const defaultName = isDefault ? (name ?? 'default') : null;
    return { names, isExport, isDefault, isType, kind: kindLower.replace(/declaration$/, ''), defaultName };
  }
  return { names, isExport, isDefault, isType: false, kind: 'other' };
}

function bindingsOfImport(stmt) {
  const out = [];
  const clause = stmt.importClause;
  if (!clause) return out; // side-effect import
  if (clause.name) out.push(clause.name.text); // default import binding
  if (clause.namedBindings) {
    if (ts.isNamespaceImport(clause.namedBindings)) {
      out.push(clause.namedBindings.name.text); // import * as ns
    } else if (ts.isNamedImports(clause.namedBindings)) {
      for (const el of clause.namedBindings.elements) out.push(el.name.text);
    }
  }
  return out;
}

const items = [];
const reExports = [];
const exportAssignments = [];
const moduleExports = []; // opaque `module.exports = ...`-style statements

for (const stmt of sf.statements) {
  const r = range(stmt);
  if (ts.isImportDeclaration(stmt)) {
    const spec = stmt.moduleSpecifier;
    const isSideEffectOnly = !stmt.importClause;
    const from = spec.text;
    const rel = from.startsWith('.');
    items.push({
      kind: 'import',
      ...r,
      exported: false,
      bindings: bindingsOfImport(stmt),
      relPath: rel ? from : null,
      sideEffectOnly: isSideEffectOnly,
      text: stmt.getText(sf),
    });
    continue;
  }

  if (ts.isExportDeclaration(stmt)) {
    const spec = stmt.moduleSpecifier ? stmt.moduleSpecifier.text : null;
    const rel = spec && spec.startsWith('.') ? spec : null;
    const isTypeOnly = !!stmt.isTypeOnly;
    const isStar = !stmt.exportClause; // export * from './x'
    const names = [];
    const locals = [];
    if (stmt.exportClause && ts.isNamedExports(stmt.exportClause)) {
      for (const el of stmt.exportClause.elements) {
        names.push(el.name.text);                          // the EXPORTED name
        locals.push((el.propertyName ?? el.name).text);    // the LOCAL binding it re-exports
      }
    } else if (stmt.exportClause && ts.isNamespaceExport(stmt.exportClause)) {
      names.push(stmt.exportClause.name.text);
      locals.push(stmt.exportClause.name.text);
    }
    const entry = { kind: 'reexport', ...r, isTypeOnly, isStar, names, locals, relPath: rel, spec, text: stmt.getText(sf) };
    reExports.push(entry);
    items.push(entry);
    continue;
  }

  const info = exportedNamesOfStatement(stmt);
  if (ts.isExportAssignment(stmt)) {
    // Distinguish `export = Foo` (CommonJS-style, forbids splitting) from
    // `export default Foo` (standard ES default; splitting is fine).
    const isDefault = !stmt.isExportEquals;
    const pos = lc(stmt.getStart(sf));
    if (isDefault) {
      const dts = r;
      items.push({
        kind: 'export-default',
        ...r,
        exported: true,
        names: [{ name: 'default', isType: false }],
        text: stmt.getText(sf),
      });
    } else {
      moduleExports.push({ kind: 'export-assignment', line: pos.line, character: pos.char });
      items.push({ kind: 'export-assignment', ...r, exported: true, names: [] });
    }
    continue;
  }
  if (ts.isExpressionStatement(stmt)) {
    // `module.exports = ...` or other opaque CJS interop — keep, but flag
    items.push({ kind: 'expression', ...r, exported: false, names: [], text: stmt.getText(sf) });
    continue;
  }

  items.push({
    kind: info.kind,
    ...r,
    exported: info.isExport,
    defaultExport: !!info.isDefault,
    isType: !!info.isType,
    names: info.names,
    text: stmt.getText(sf),
  });
}

// originally-exported surface: every name exported by the module
const surface = [];
for (const it of items) {
  if (it.kind === 'import') continue;
  if (it.kind === 'reexport') {
    if (it.isStar) surface.push({ name: '*', isType: false, star: true });
    else for (const n of it.names) surface.push({ name: n, isType: it.isTypeOnly });
    continue;
  }
  if (it.defaultExport) {
    const decl = it.names[0];
    surface.push({ name: 'default', isType: false, defaultOf: decl ? decl.name : null });
    if (decl) surface.push({ name: decl.name, isType: decl.isType ?? false });
    continue;
  }
  if (it.exported) {
    for (const n of it.names) surface.push(n);
  }
}

console.log(JSON.stringify({ file: abs, items, surface, moduleExportsAssignments: moduleExports, lineCount: lines.length }));
