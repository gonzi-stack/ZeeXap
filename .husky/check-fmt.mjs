import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";
import { join } from "node:path";

function cargoBinary() {
  const home = process.env.USERPROFILE ?? process.env.HOME ?? "";
  const name = process.platform === "win32" ? "cargo.exe" : "cargo";
  const local = join(home, ".cargo", "bin", name);

  return existsSync(local) ? local : "cargo";
}

const runs = [
  ["fmt", "--all", "--", "--check"],
  ["fmt", "--manifest-path", "crates/zeexap-setup/Cargo.toml", "--", "--check"]
];

const cargo = cargoBinary();

for (const args of runs) {
  try {
    execFileSync(cargo, args, { stdio: "inherit" });
  } catch (error) {
    if (error.code === "ENOENT") {
      console.warn("aviso: no encontre cargo, me salteo el control de formato");
      process.exit(0);
    }

    process.exit(1);
  }
}
