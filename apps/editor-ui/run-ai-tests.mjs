import { spawnSync } from "node:child_process";

const files = process.argv.slice(2);
let totalPass = 0;
let totalFail = 0;
const failed = [];

for (const f of files) {
  const r = spawnSync(
    process.execPath,
    ["--import", "tsx", "--test", `tests/${f}.test.ts`],
    { encoding: "utf8", cwd: process.cwd(), shell: false },
  );
  const out = `${r.stdout ?? ""}${r.stderr ?? ""}`;
  const pass = Number(/^. pass (\d+)$/m.exec(out)?.[1] ?? 0);
  const fail = Number(/^. fail (\d+)$/m.exec(out)?.[1] ?? 0);
  totalPass += pass;
  totalFail += fail;
  if (fail > 0) failed.push(f);
  console.log(`${fail === 0 ? "OK  " : "FAIL"} ${f.padEnd(28)} pass=${pass} fail=${fail}`);
}
console.log(`---\nTOTAL pass=${totalPass} fail=${totalFail}`);
if (failed.length) console.log(`FAILED: ${failed.join(", ")}`);
process.exit(totalFail > 0 ? 1 : 0);
