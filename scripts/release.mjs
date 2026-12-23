// Publica una versión: sube la etiqueta y GitHub Actions compila y crea el release
// (.github/workflows/release.yml). El texto de la etiqueta son las novedades.
// Uso: pnpm release "Qué cambió en esta versión"
import { execFileSync, spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { homedir } from "node:os";
import { delimiter, join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

const REPO = "stkabir/veeet";
const USAGE = 'pnpm release "Qué cambió en esta versión"';
const root = join(import.meta.dirname, "..");

function fail(message) {
  console.error(`\n${message}`);
  process.exit(1);
}

function git(...args) {
  try {
    return execFileSync("git", args, { cwd: root, encoding: "utf8" }).trim();
  } catch {
    fail(`Falló: git ${args.join(" ")}`);
  }
}

const notes = process.argv.slice(2).join(" ").trim();
if (!notes) fail(`Indica las novedades: ${USAGE}`);

// Cargo.toml es el único lugar donde se cambia la versión.
const manifest = readFileSync(join(root, "Cargo.toml"), "utf8");
const version = manifest.match(/^version = "(.+)"/m)?.[1];
if (!version) fail("No se encontró la versión en Cargo.toml.");
const tag = `v${version}`;

// El cambio de versión no necesita commit previo: lo hace este script.
const withoutVersion = (text) => text.replaceAll("\r\n", "\n").replace(/^version = ".+"/m, "").trim();
if (
  git("status", "--porcelain", "--", ".", ":!Cargo.toml", ":!Cargo.lock") ||
  withoutVersion(manifest) !== withoutVersion(git("show", "HEAD:Cargo.toml"))
) {
  fail("Hay cambios sin confirmar, aparte de la versión. Haz el commit antes de publicar.");
}

git("fetch", "origin", "main", "--tags");
if (git("rev-parse", "HEAD") !== git("rev-parse", "origin/main")) {
  fail("Tu commit no es el último de origin/main. Sincroniza main (git pull / git push) antes de publicar.");
}
if (git("tag", "--list", tag)) fail(`La etiqueta ${tag} ya existe. Sube la versión en Cargo.toml.`);
if (spawnSync("gh", ["auth", "status"], { stdio: "ignore" }).status !== 0) {
  fail("GitHub CLI no está listo. Ejecuta: gh auth login");
}

// La carpeta de rustup no está en el PATH de todas las terminales. Windows escribe "Path".
const pathKey = Object.keys(process.env).find((key) => key.toUpperCase() === "PATH") ?? "PATH";
const buildPath = `${join(homedir(), ".cargo", "bin")}${delimiter}${process.env[pathKey] ?? ""}`;
const cargo = (...args) =>
  spawnSync("cargo", args, { cwd: root, stdio: "inherit", env: { ...process.env, [pathKey]: buildPath } }).status === 0;

// Copia la versión a Cargo.lock sin tocar las demás dependencias.
if (!cargo("update", "--workspace", "--offline")) fail("No se pudo actualizar Cargo.lock. No se publicó nada.");
if (git("status", "--porcelain")) {
  git("commit", "--message", tag, "--", "Cargo.toml", "Cargo.lock");
  git("push", "origin", "HEAD:main");
}

// verbatim: sin esto, git borraría las líneas de las novedades que empiezan con #.
git("tag", "--annotate", "--cleanup=verbatim", "--message", notes, tag);
if (spawnSync("git", ["push", "origin", `refs/tags/${tag}`], { cwd: root, stdio: "inherit" }).status !== 0) {
  git("tag", "--delete", tag);
  fail(`No se pudo subir la etiqueta ${tag}. No se publicó nada.`);
}
console.log(`\nEtiqueta ${tag} publicada. GitHub está compilando; puedes salir con Ctrl+C sin detenerlo.`);

function findRun() {
  const list = spawnSync(
    "gh",
    ["run", "list", "--repo", REPO, "--workflow", "release.yml", "--branch", tag, "--limit", "1", "--json", "databaseId", "--jq", ".[0].databaseId // empty"],
    { encoding: "utf8" },
  );
  return list.stdout?.trim();
}

// El workflow tarda unos segundos en aparecer.
let run = findRun();
for (let attempt = 0; !run && attempt < 10; attempt++) {
  await sleep(3000);
  run = findRun();
}
if (!run) fail(`No se encontró el workflow. Revísalo en https://github.com/${REPO}/actions`);

const watch = spawnSync("gh", ["run", "watch", run, "--repo", REPO, "--exit-status", "--interval", "15"], { stdio: "inherit" });
if (watch.status !== 0) {
  fail(`El workflow falló o se perdió la conexión: https://github.com/${REPO}/actions/runs/${run}\nPara reintentarlo: gh run rerun ${run} --failed --repo ${REPO}`);
}
console.log(`\nPublicado: https://github.com/${REPO}/releases/tag/${tag}`);
