// 从旧版标签构建文档归档，放进主站产物的子路径（如 /v3/）。
// 用法：node scripts/docs-archive/build.mjs，需先跑 vitepress build docs。
//
// 源文件直接取自标签，仓库里不留副本；config.mts 与 theme 外面各包一层
// （scripts/docs-archive/overlay/），负责子路径、旧版提示与禁止收录。
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { build } from "vitepress";

const ARCHIVES = [{ version: "v3", tag: "v3.2.0" }];

const root = path.resolve(import.meta.dirname, "../..");
const dist = path.join(root, "docs/.vitepress/dist");
const overlay = path.join(import.meta.dirname, "overlay");
// 工作目录须在仓库内，归档里的 import 才能解析到根目录的 node_modules。
const work = path.join(root, ".docs-archive");

const git = (...args) => execFileSync("git", ["-C", root, ...args], { maxBuffer: 1 << 28 });

function extract(tag, dir) {
  for (const file of git("ls-tree", "-r", "--name-only", "-z", tag, "docs").toString().split("\0")) {
    // 更新日志只在主站维护一份；旧宣传页已并入 /boss-key。
    if (!file || /^docs\/((en|zh-tw)\/)?(changelog|promote)\//.test(file)) continue;
    const target = path.join(dir, file);
    fs.mkdirSync(path.dirname(target), { recursive: true });
    fs.writeFileSync(target, git("show", `${tag}:${file}`));
  }
}

if (!fs.existsSync(path.join(dist, "index.html"))) {
  console.error("找不到主站产物，请先运行 vitepress build docs");
  process.exit(1);
}

for (const { version, tag } of ARCHIVES) {
  const dir = path.join(work, version);
  fs.rmSync(dir, { recursive: true, force: true });
  try {
    git("rev-parse", "--verify", `${tag}^{commit}`);
  } catch {
    console.error(`找不到标签 ${tag}，请先运行 git fetch --tags`);
    process.exit(1);
  }
  extract(tag, dir);

  const vp = path.join(dir, "docs/.vitepress");
  fs.renameSync(path.join(vp, "config.mts"), path.join(vp, "config.base.mts"));
  fs.renameSync(path.join(vp, "theme/index.ts"), path.join(vp, "theme/base.ts"));
  fs.cpSync(overlay, vp, { recursive: true });
  fs.writeFileSync(path.join(vp, "archive.json"), JSON.stringify({ version, tag }));

  const outDir = path.join(dist, version);
  await build(path.join(dir, "docs"), { outDir });
  // 旧版客户端只读主站根目录的 releases.json，归档里不留过期副本。
  for (const f of ["releases.json", "robots.txt", "sitemap.xml"]) fs.rmSync(path.join(outDir, f), { force: true });
  console.log(`已归档 ${tag} → /${version}/`);
}
fs.rmSync(work, { recursive: true, force: true });
