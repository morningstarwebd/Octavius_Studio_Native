/**
 * generate-migration-graph.cjs
 *
 * Scans the actual TypeScript AST of `apps/editor-ui` to produce:
 *   - rust/engine/docs/native/MIGRATION_GRAPH_RAW.json
 *   - rust/engine/docs/native/MIGRATION_GRAPH_SUMMARY.md
 *
 * Keeps track of AST dependency order, hub files, and engine closures.
 */
const fs = require("fs");
const path = require("path");

const ROOT_DIR = path.resolve(__dirname, "../../../../apps/editor-ui");
const DOCS_DIR = path.resolve(__dirname, "../../docs/native");
const OUT_RAW = path.join(DOCS_DIR, "MIGRATION_GRAPH_RAW.json");
const OUT_SUMMARY = path.join(DOCS_DIR, "MIGRATION_GRAPH_SUMMARY.md");

const tsPath = path.join(ROOT_DIR, "node_modules/typescript");
const ts = require(tsPath);

function getFiles(dir, rel = "") {
  let res = [];
  const entries = fs.readdirSync(dir, { withFileTypes: true });
  for (const entry of entries) {
    if (
      entry.name === "node_modules" ||
      entry.name === ".next" ||
      entry.name === "dist" ||
      entry.name === "build" ||
      entry.name.startsWith(".")
    ) {
      continue;
    }
    const full = path.join(dir, entry.name);
    const r = rel ? rel + "/" + entry.name : entry.name;
    if (entry.isDirectory()) {
      res = res.concat(getFiles(full, r));
    } else if (/\.(ts|tsx)$/.test(entry.name)) {
      res.push(r.replace(/\\/g, "/"));
    }
  }
  return res;
}

const allFiles = getFiles(ROOT_DIR).sort();
const fileSet = new Set(allFiles);

function resolveImport(fromFile, spec) {
  let target = spec;
  if (spec.startsWith("@/")) {
    target = "src/" + spec.slice(2);
  } else if (spec.startsWith(".")) {
    const fromDir = path.dirname(fromFile);
    target = path.posix.normalize(fromDir === "." ? spec : fromDir + "/" + spec);
  } else {
    return { kind: "external", resolved: spec };
  }

  const candidates = [
    target,
    target + ".ts",
    target + ".tsx",
    target + ".d.ts",
    target + "/index.ts",
    target + "/index.tsx",
    target + "/index.d.ts",
  ];

  for (const c of candidates) {
    if (fileSet.has(c) || fs.existsSync(path.join(ROOT_DIR, c))) {
      return { kind: "local", resolved: c };
    }
  }
  return { kind: "unresolved", resolved: target };
}

function extractExports(sf) {
  const exports = new Set();
  for (const stmt of sf.statements) {
    const isExported =
      stmt.modifiers &&
      stmt.modifiers.some((m) => m.kind === ts.SyntaxKind.ExportKeyword);
    if (isExported) {
      if (
        (ts.isFunctionDeclaration(stmt) ||
          ts.isClassDeclaration(stmt) ||
          ts.isInterfaceDeclaration(stmt) ||
          ts.isTypeAliasDeclaration(stmt) ||
          ts.isEnumDeclaration(stmt)) &&
        stmt.name
      ) {
        exports.add(stmt.name.text);
      } else if (ts.isVariableStatement(stmt)) {
        for (const d of stmt.declarationList.declarations) {
          if (ts.isIdentifier(d.name)) exports.add(d.name.text);
        }
      }
    } else if (
      ts.isExportDeclaration(stmt) &&
      stmt.exportClause &&
      ts.isNamedExports(stmt.exportClause)
    ) {
      for (const el of stmt.exportClause.elements) {
        exports.add(el.name.text);
      }
    }
  }
  return Array.from(exports).sort();
}

console.log("Analyzing", allFiles.length, "TypeScript files in apps/editor-ui...");
const nodes = [];
const nodeBySource = new Map();
const importedByMap = new Map();
let totalLocalEdges = 0;
let unresolvedCount = 0;
const uniqueExternals = new Set();

for (const f of allFiles) {
  importedByMap.set(f, []);
}

for (const f of allFiles) {
  const fullPath = path.join(ROOT_DIR, f);
  const content = fs.readFileSync(fullPath, "utf8");
  const stat = fs.statSync(fullPath);
  const isTsx = f.endsWith(".tsx");
  const sf = ts.createSourceFile(
    f,
    content,
    ts.ScriptTarget.Latest,
    true,
    isTsx ? ts.ScriptKind.TSX : ts.ScriptKind.TS
  );

  const imports = [];
  const localImports = new Set();
  const externalImports = new Set();

  function visit(node) {
    if (ts.isImportDeclaration(node) || ts.isExportDeclaration(node)) {
      if (node.moduleSpecifier && ts.isStringLiteral(node.moduleSpecifier)) {
        const spec = node.moduleSpecifier.text;
        const res = resolveImport(f, spec);
        imports.push({
          spec,
          dynamic: false,
          resolved: res.resolved,
          kind: res.kind,
        });
        if (res.kind === "local") {
          localImports.add(res.resolved);
          totalLocalEdges++;
        } else if (res.kind === "external") {
          externalImports.add(res.resolved);
          uniqueExternals.add(res.resolved);
        } else {
          unresolvedCount++;
        }
      }
    } else if (
      ts.isCallExpression(node) &&
      node.expression.kind === ts.SyntaxKind.ImportKeyword &&
      node.arguments.length > 0 &&
      ts.isStringLiteral(node.arguments[0])
    ) {
      const spec = node.arguments[0].text;
      const res = resolveImport(f, spec);
      imports.push({
        spec,
        dynamic: true,
        resolved: res.resolved,
        kind: res.kind,
      });
      if (res.kind === "local") {
        localImports.add(res.resolved);
        totalLocalEdges++;
      } else if (res.kind === "external") {
        externalImports.add(res.resolved);
        uniqueExternals.add(res.resolved);
      } else {
        unresolvedCount++;
      }
    }
    ts.forEachChild(node, visit);
  }
  visit(sf);

  const exports = extractExports(sf);
  const nodeObj = {
    source: f,
    kind: isTsx ? "tsx" : "ts",
    bytes: stat.size,
    imports,
    localImports: Array.from(localImports).sort(),
    externalImports: Array.from(externalImports).sort(),
    exports,
    importedBy: [],
  };

  nodes.push(nodeObj);
  nodeBySource.set(f, nodeObj);
}

// Compute importedBy
for (const n of nodes) {
  for (const dep of n.localImports) {
    const list = importedByMap.get(dep);
    if (list) list.push(n.source);
  }
}
for (const n of nodes) {
  n.importedBy = (importedByMap.get(n.source) || []).sort();
}

// Compute closures
const adj = new Map();
for (const n of nodes) {
  adj.set(n.source, n.localImports);
}

function getClosure(seeds) {
  const visited = new Set();
  const queue = [...seeds];
  for (const s of queue) visited.add(s);
  while (queue.length > 0) {
    const curr = queue.shift();
    const neighbors = adj.get(curr) || [];
    for (const neighbor of neighbors) {
      if (!visited.has(neighbor)) {
        visited.add(neighbor);
        queue.push(neighbor);
      }
    }
  }
  return Array.from(visited).sort();
}

function topoSort(targetNodes, adjacency) {
  const inDegree = new Map();
  const subAdj = new Map();
  const set = new Set(targetNodes);
  for (const n of targetNodes) {
    inDegree.set(n, 0);
    subAdj.set(n, []);
  }
  for (const u of targetNodes) {
    for (const v of adjacency.get(u) || []) {
      if (set.has(v)) {
        subAdj.get(v).push(u);
        inDegree.set(u, (inDegree.get(u) || 0) + 1);
      }
    }
  }
  const queue = targetNodes.filter((n) => inDegree.get(n) === 0).sort();
  const res = [];
  while (queue.length > 0) {
    const u = queue.shift();
    res.push(u);
    for (const v of subAdj.get(u)) {
      inDegree.set(v, inDegree.get(v) - 1);
      if (inDegree.get(v) === 0) queue.push(v);
    }
    queue.sort();
  }
  if (res.length < targetNodes.length) {
    for (const n of targetNodes) {
      if (!res.includes(n)) res.push(n);
    }
  }
  return res;
}

const engineFiles = allFiles
  .filter((f) => f.startsWith("src/features/editor/engine/"))
  .sort();
const engineClosure = getClosure(engineFiles);

const engineCoreSeed = [
  "src/features/editor/engine/engine-core.ts",
  "src/features/editor/engine/commands.ts",
  "src/features/editor/engine/selectors.ts",
].filter((s) => fileSet.has(s));
const engineCoreClosure = getClosure(engineCoreSeed);
const orderedEngineCoreClosure = topoSort(engineCoreClosure, adj);

const counts = {
  files: allFiles.length,
  ts: nodes.filter((n) => n.kind === "ts").length,
  tsx: nodes.filter((n) => n.kind === "tsx").length,
  localEdges: totalLocalEdges,
  externalImports: uniqueExternals.size,
  unresolvedLocal: unresolvedCount,
};

const rawGraph = {
  root: "apps/editor-ui",
  generatedFromActualAST: true,
  generatedAt: new Date().toISOString(),
  counts,
  engine: {
    engineFiles,
    engineClosure,
    engineCoreSeed,
    engineCoreClosure,
    orderedEngineCoreClosure,
  },
  nodes,
};

fs.writeFileSync(OUT_RAW, JSON.stringify(rawGraph, null, 2), "utf8");
console.log("Wrote", OUT_RAW);

// Generate Summary Markdown
const topHubs = [...nodes]
  .sort((a, b) => b.importedBy.length - a.importedBy.length)
  .slice(0, 35);

const summaryLines = [
  "# Migration graph summary",
  "",
  "Generated from AST analysis of actual TypeScript imports. Web editor remains unchanged.",
  "",
  `- files: ${counts.files}`,
  `- ts: ${counts.ts}`,
  `- tsx: ${counts.tsx}`,
  `- local edges: ${counts.localEdges}`,
  `- unresolved local imports: ${counts.unresolvedLocal}`,
  `- engine closure: ${engineClosure.length}`,
  `- engine-core/commands/selectors closure: ${engineCoreClosure.length}`,
  "",
  "## Engine core closure (AST dependency order)",
  "",
  ...orderedEngineCoreClosure.map((f, i) => `${i + 1}. ${f}`),
  "",
  "## Top hub files by imported-by",
  "",
  "| source | kind | local imports | external imports | imported by |",
  "|---|---:|---:|---:|---:|",
  ...topHubs.map(
    (h) =>
      `| ${h.source} | ${h.kind} | ${h.localImports.length} | ${h.externalImports.length} | ${h.importedBy.length} |`
  ),
  "",
];

fs.writeFileSync(OUT_SUMMARY, summaryLines.join("\n"), "utf8");
console.log("Wrote", OUT_SUMMARY);
console.log("Graph generation completed successfully.");
