import { existsSync, readdirSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";

const LIBRARY_NAMES = ["libclang.dll", "clang.dll", "libclang.so", "libclang.dylib"];

/** True only when the directory actually contains a loadable libclang. */
export function hasLibclang(dir) {
  if (!dir || !existsSync(dir)) return false;
  return LIBRARY_NAMES.some((file) => existsSync(join(dir, file)));
}

/**
 * Find a libclang directory. A valid value already in the environment wins;
 * stale %TEMP% paths are replaced. Stable Python wheel installs and the usual
 * LLVM locations are checked so a temp cleanup cannot break `pnpm dev`.
 */
export function findLibclangDir(currentPath = process.env.LIBCLANG_PATH) {
  const dirs = [];
  if (currentPath) dirs.push(currentPath);

  const home = homedir();
  for (const base of [
    join(home, "AppData", "Roaming", "Python"),
    join(home, "AppData", "Local", "Programs", "Python"),
  ]) {
    if (!existsSync(base)) continue;
    for (const version of readdirSync(base)) {
      dirs.push(join(base, version, "site-packages", "clang", "native"));
      dirs.push(join(base, version, "Lib", "site-packages", "clang", "native"));
    }
  }

  dirs.push("C:\\Program Files\\LLVM\\bin", "C:\\Program Files (x86)\\LLVM\\bin");
  for (const year of ["2022", "2019"]) {
    for (const edition of ["Community", "Professional", "Enterprise", "BuildTools"]) {
      dirs.push(join("C:\\Program Files\\Microsoft Visual Studio", year, edition,
        "VC", "Tools", "Llvm", "x64", "bin"));
    }
  }
  return dirs.find(hasLibclang) ?? null;
}
