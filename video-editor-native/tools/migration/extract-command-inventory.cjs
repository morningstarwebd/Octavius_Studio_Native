const fs = require("fs");
const path = require("path");
const ts = require("D:/Octavius_Studio_Native/video-editor/node_modules/typescript/lib/typescript.js");

const ROOT = "D:/Octavius_Studio_Native/video-editor";
const NATIVE = "D:/Octavius_Studio_Native/video-editor-native";
const ENGINE_CORE = path.join(ROOT, "src/features/editor/engine/engine-core.ts");
const COMMANDS = path.join(ROOT, "src/features/editor/engine/commands.ts");
const RUST_COMMANDS = path.join(NATIVE, "crates/octavius-core/src/commands.rs");
const RUST_REDUCER = path.join(NATIVE, "crates/octavius-core/src/reducer.rs");
const OUT = process.argv[2] || path.join(NATIVE, "docs/native/COMMAND_INVENTORY.json");

function sourceFile(p) {
  return ts.createSourceFile(p, fs.readFileSync(p, "utf8"), ts.ScriptTarget.Latest, true, ts.ScriptKind.TS);
}

function stringLiteral(node) {
  return ts.isStringLiteral(node) ? node.text : null;
}

function commandUnion(sf) {
  let alias = null;
  function visit(n) {
    if (ts.isTypeAliasDeclaration(n) && n.name.text === "EditorCommand") alias = n;
    ts.forEachChild(n, visit);
  }
  visit(sf);
  if (!alias || !ts.isUnionTypeNode(alias.type)) return [];
  const out = [];
  for (const m of alias.type.types) {
    if (!ts.isTypeLiteralNode(m)) continue;
    let command = null;
    let payload = null;
    for (const member of m.members) {
      const name = member.name && "text" in member.name ? member.name.text : "";
      if (name === "type" && ts.isLiteralTypeNode(member.type)) {
        command = member.type.literal.getText(sf).slice(1, -1);
      } else if (name === "payload") {
        payload = extractPayloadType(member.type, sf);
      }
    }
    if (command) {
      out.push({
        command,
        payload,
        line: sf.getLineAndCharacterOfPosition(m.getStart(sf)).line + 1,
      });
    }
  }
  return out;
}

function extractPayloadType(node, sf) {
  if (ts.isTypeLiteralNode(node)) {
    const fields = [];
    const optional = [];
    for (const member of node.members) {
      if (!ts.isPropertySignature(member) || !member.name) continue;
      const name = member.name.getText(sf);
      fields.push(name);
      if (member.questionToken) optional.push(name);
    }
    return { kind: "object", fields, optional };
  }
  if (ts.isTypeReferenceNode(node)) return { kind: "named", name: node.getText(sf) };
  if (ts.isTypeOperatorNode(node)) return { kind: "operator", text: node.getText(sf) };
  return { kind: "other", text: node.getText(sf) };
}

function mutationCommands(sf) {
  let list = [];
  function visit(n) {
    if (ts.isVariableDeclaration(n) && n.name.getText(sf) === "EDIT_MUTATION_COMMANDS" && n.initializer) {
      if (ts.isNewExpression(n.initializer) && n.initializer.arguments.length === 1 && ts.isArrayLiteralExpression(n.initializer.arguments[0])) {
        list = n.initializer.arguments[0].elements.map(stringLiteral).filter(Boolean);
      } else if (ts.isArrayLiteralExpression(n.initializer)) {
        list = n.initializer.elements.map(stringLiteral).filter(Boolean);
      }
    }
    ts.forEachChild(n, visit);
  }
  visit(sf);
  return list;
}

function reducerCases(sf) {
  const out = [];
  function findReducer(n) {
    if (ts.isFunctionDeclaration(n) && n.name && n.name.text === "reducer") return n;
    let found = null;
    n.forEachChild((c) => {
      const x = findReducer(c);
      if (x) found = x;
    });
    return found;
  }
  const reducer = findReducer(sf);
  if (!reducer) return out;
  function visit(n) {
    if (ts.isCaseClause(n) && n.expression && ts.isStringLiteral(n.expression)) {
      out.push({
        command: n.expression.text,
        line: sf.getLineAndCharacterOfPosition(n.getStart(sf)).line + 1,
        bodyLength: n.getText(sf).length,
      });
    }
    ts.forEachChild(n, visit);
  }
  visit(reducer);
  return out;
}

function factories(sf) {
  const out = [];
  function visit(n) {
    const exported = (ts.getCombinedModifierFlags(n) & ts.ModifierFlags.Export) !== 0;
    if (exported) {
      if (ts.isFunctionDeclaration(n)) {
        const f = scanFactory(n.name.getText(sf), n.body, sf);
        if (f) out.push(f);
      } else if (ts.isVariableStatement(n)) {
        for (const d of n.declarationList.declarations) {
          const f = scanFactory(d.name.getText(sf), d.initializer, sf);
          if (f) out.push(f);
        }
      }
    }
    ts.forEachChild(n, visit);
  }
  visit(sf);
  return out;
}

function scanFactory(name, node, sf) {
  if (!node) return null;
  const seen = [];
  function unwrapParen(n) {
    while (n && ts.isParenthesizedExpression(n)) n = n.expression;
    return n;
  }
  function find(n) {
    if (ts.isReturnStatement(n) && n.expression) {
      const obj = unwrapParen(n.expression);
      if (obj && ts.isObjectLiteralExpression(obj)) {
        let command = null;
        let payloadKeys = [];
        for (const prop of obj.properties) {
          if (!ts.isPropertyAssignment(prop)) continue;
          const propName = prop.name.getText(sf);
          if (propName === "type") {
            const v = unwrapParen(prop.initializer);
            if (v && ts.isStringLiteral(v)) command = v.text;
          }
          if (propName === "payload" && ts.isObjectLiteralExpression(prop.initializer)) {
            payloadKeys = prop.initializer.properties
              .map((p) => (p.name ? p.name.getText(sf) : ""))
              .filter(Boolean);
          }
        }
        if (command) {
          seen.push({
            name,
            command,
            payloadKeys,
            line: sf.getLineAndCharacterOfPosition(n.getStart(sf)).line + 1,
          });
        }
      }
    }
    n.forEachChild(find);
  }
  find(node);
  if (!seen.length) return null;
  return { name, commands: [...new Set(seen.map((x) => x.command))], details: seen };
}

function readRustCommands(file) {
  const text = fs.readFileSync(file, "utf8");
  const start = text.indexOf("pub enum EditorCommand");
  if (start < 0) return { variants: [], map: {} };
  let i = text.indexOf("{", start);
  let depth = 0;
  let end = i;
  for (; end < text.length; end++) {
    const ch = text[end];
    if (ch === "{") depth++;
    if (ch === "}") {
      depth--;
      if (depth === 0) break;
    }
  }
  const block = text.slice(i + 1, end);
  const lines = block.split(/\r?\n/);
  const variants = [];
  let rename = null;
  const matchingEnd = (s, open) => {
    let d = 0;
    for (let k = open; k < s.length; k++) {
      if (s[k] === "{") d++;
      if (s[k] === "}") {
        d--;
        if (d === 0) return k;
      }
    }
    return -1;
  };
  const payloadFields = (body) =>
    body
      .split(/\r?\n/)
      .map((l) => l.trim())
      .filter(Boolean)
      .map((l) => {
        const m = l.match(/^(?:#\s*\[\s*serde\([^)]*\)\s*\]\s*)?(?:pub\s+)?([A-Za-z0-9_]+)\s*:\s*(.*?),?$/);
        return m ? `${m[1]}=${m[2].trim()}` : null;
      })
      .filter(Boolean)
      .join(";");

  for (let j = 0; j < lines.length; j++) {
    const line = lines[j];
    const attr = line.match(/#\s*\[\s*serde\(([^)]*)\)\s*\]/);
    if (attr) {
      const m = attr[1].match(/rename\s*=\s*"([^"]+)"/);
      if (m) rename = m[1];
      continue;
    }
    const variant = line.match(/^ {4}([A-Za-z0-9]+)\s*(?:[{(]|,|$)/);
    if (!variant) continue;
    const rustName = variant[1];
    const brace = line.indexOf("{");
    const paren = line.indexOf("(");
    let kind = "unit";
    let payload = "";
    if (brace >= 0) {
      kind = "record";
      const close = matchingEnd(line, brace);
      if (close >= 0) {
        payload = payloadFields(line.slice(brace + 1, close));
      } else {
        let d = 1;
        let k = j + 1;
        const parts = [];
        for (; k < lines.length; k++) {
          for (const ch of lines[k]) {
            if (ch === "{") d++;
            else if (ch === "}") {
              d--;
              if (d === 0) break;
            }
          }
          if (d === 0) break;
          parts.push(lines[k]);
        }
        payload = payloadFields(parts.join("\n"));
        j = k;
      }
    } else if (paren >= 0) {
      kind = "tuple";
      let s = line;
      let d = 0;
      let close = -1;
      for (let k = paren; k < s.length; k++) {
        if (s[k] === "(") d++;
        else if (s[k] === ")") {
          d--;
          if (d === 0) {
            close = k;
            break;
          }
        }
      }
      if (close >= 0) payload = s.slice(paren + 1, close);
      else {
        let k = j + 1;
        const parts = [s.slice(paren + 1)];
        for (; k < lines.length; k++) {
          parts.push(lines[k]);
          if (/\)\s*,?\s*$/.test(lines[k])) break;
        }
        payload = parts.join(" ").trim().replace(/\)\s*,?$/, "");
        j = k;
      }
    }
    variants.push({ name: rustName, wire: rename || rustName, payload: payload.trim(), kind, line: j + 1 });
    rename = null;
  }
  const map = Object.fromEntries(variants.map((v) => [v.name, v.wire]));
  return { variants, map };
}

function rustReducerCases(file) {
  const text = fs.readFileSync(file, "utf8");
  const out = new Set();
  for (const m of text.matchAll(/EditorCommand::([A-Za-z0-9]+)(?![A-Za-z0-9_])/g)) out.add(m[1]);
  return [...out];
}

function toRustName(command, rust) {
  const direct = rust.variants.find((v) => v.wire === command);
  if (direct) return direct.name;
  const pascal = command
    .toLowerCase()
    .replace(/(^|_)([a-z0-9])/g, (_, _sep, ch) => ch.toUpperCase())
    .replace(/_+/g, "");
  if (command === "SET_TEXT_BEHIND_ROTOSCOPE") return "SetTextBehindRotoscope";
  if (command === "UPDATE_TRANSITION") return "UpdateTransition";
  const fallback = rust.variants.find((v) => v.name === pascal);
  return fallback ? fallback.name : null;
}

const engineSF = sourceFile(ENGINE_CORE);
const commandSF = sourceFile(COMMANDS);
const commandTypes = commandUnion(engineSF);
const cases = reducerCases(engineSF);
const inv = mutationCommands(engineSF);
const factoryList = factories(commandSF);
const rustCommands = readRustCommands(RUST_COMMANDS);
const rustReducer = rustReducerCases(RUST_REDUCER);

const commands = new Map();
for (const c of commandTypes) {
  commands.set(c.command, {
    command: c.command,
    ts_type: c.payload,
    ts_line: c.line,
    factories: [],
    reducer_case: false,
    in_edit_mutation_commands: false,
  });
}
for (const c of cases) {
  const o = commands.get(c.command) || { command: c.command };
  o.reducer_case = true;
  o.reducer_line = c.line;
  commands.set(c.command, o);
}
for (const c of inv) {
  const o = commands.get(c) || { command: c };
  o.in_edit_mutation_commands = true;
  commands.set(c, o);
}
for (const f of factoryList) {
  for (const cmd of f.commands) {
    const o = commands.get(cmd) || { command: cmd };
    o.factories = o.factories || [];
    o.factories.push({ name: f.name, details: f.details });
    commands.set(cmd, o);
  }
}

for (const [cmd, info] of commands) {
  const rustName = toRustName(cmd, rustCommands);
  info.rust_variant = rustName;
  info.rust_payload = rustCommands.variants.find((v) => v.name === rustName)?.payload || null;
  info.rust_reducer = Boolean(rustName) && rustReducer.includes(rustName);
}

const extraRustCommands = rustCommands.variants
  .map((v) => v.wire)
  .filter((wire) => !commands.has(wire) && wire !== "LOAD_PROJECT")
  .sort();

fs.writeFileSync(
  OUT,
  JSON.stringify(
    {
      generatedAt: new Date().toISOString(),
      tsSources: {
        engineCore: "D:/Octavius_Studio_Native/video-editor/src/features/editor/engine/engine-core.ts",
        commands: "D:/Octavius_Studio_Native/video-editor/src/features/editor/engine/commands.ts",
      },
      counts: {
        ts_type_commands: commandTypes.length,
        ts_reducer_cases: cases.length,
        ts_edit_mutation_commands: inv.length,
        ts_factories: factoryList.length,
        ts_factory_command_emissions: factoryList.reduce((n, f) => n + f.details.length, 0),
        rust_command_variants: rustCommands.variants.length,
        rust_reducer_cases: rustReducer.length,
        commands_with_rust_variant: [...commands.values()].filter((x) => x.rust_variant).length,
        commands_with_rust_reducer: [...commands.values()].filter((x) => x.rust_reducer).length,
      },
      extraRustCommands,
      commands: [...commands.values()].sort((a, b) => a.command.localeCompare(b.command)),
      rust_variants: rustCommands.variants,
      rust_reducer: rustReducer,
    },
    null,
    2
  ),
  "utf8"
);

console.log(
  JSON.stringify(
    {
      out: OUT,
      commands: commands.size,
      counts: {
        ts: commandTypes.length,
        cases: cases.length,
        factories: factoryList.length,
        rust: rustCommands.variants.length,
      },
    },
    null,
    2
  )
);
