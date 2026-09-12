// 文档站内链接与锚点检查：以 VitePress 构建产物里的实际 id 为准。
// 链接来源是仓库里的 md、config.mts 与三份 locale；changelog 的动态路由页不在其中。
// 用法：node scripts/linkcheck.mjs [仓库根目录]，需先跑 pnpm docs:build。
import fs from "node:fs";
import path from "node:path";

const root = process.argv[2] ?? path.resolve(import.meta.dirname, "..");
const docs = path.join(root, "docs");
const dist = path.join(docs, ".vitepress", "dist");
const pub = path.join(docs, "public");

if (!fs.existsSync(dist)) {
  console.error("找不到构建产物，请先运行 pnpm docs:build");
  process.exit(1);
}

function walk(dir, pred, skip = new Set(), out = []) {
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) {
      if (!skip.has(e.name)) walk(p, pred, skip, out);
    } else if (pred(p)) out.push(p);
  }
  return out;
}

const decodeEntities = (s) =>
  s.replace(/&amp;/g, "&").replace(/&quot;/g, '"').replace(/&#39;/g, "'").replace(/&lt;/g, "<").replace(/&gt;/g, ">");

function urlOf(rel, ext) {
  let url = "/" + rel.replace(/\\/g, "/").replace(ext, "");
  if (url === "/index") return "/";
  if (url.endsWith("/index")) url = url.slice(0, -"index".length);
  return url;
}

const pages = new Map();
for (const f of walk(dist, (p) => p.endsWith(".html"))) {
  const html = fs.readFileSync(f, "utf8");
  const ids = new Set();
  for (const m of html.matchAll(/\sid="([^"]+)"/g)) ids.add(decodeEntities(m[1]));
  pages.set(urlOf(path.relative(dist, f), /\.html$/), ids);
}

const resolvePage = (p) => (pages.has(p) ? p : pages.has(p + "/") ? p + "/" : null);

const problems = [];
let checked = 0;
function check(link, fromUrl, where) {
  checked++;
  let [p, hash] = link.split("#");
  if (p === "") p = fromUrl;
  if (/\.(png|svg|jpe?g|gif|webp|json)$/i.test(p)) {
    if (!fs.existsSync(path.join(pub, p))) problems.push(`${where}: 资源不存在 ${link}`);
    return;
  }
  const page = resolvePage(p);
  if (!page) return problems.push(`${where}: 页面不存在 ${link}`);
  if (hash && !pages.get(page).has(decodeURIComponent(hash))) {
    problems.push(`${where}: 锚点不存在 ${link}`);
  }
}

const mdFiles = walk(docs, (p) => p.endsWith(".md"), new Set([".vitepress", "node_modules", "public"]));
for (const f of mdFiles) {
  const rel = path.relative(docs, f).replace(/\\/g, "/");
  if (rel.includes("[")) continue;
  const text = fs.readFileSync(f, "utf8").replace(/```[\s\S]*?```/g, "").replace(/`[^`\n]*`/g, "");
  for (const m of text.matchAll(/\]\((\/[^)\s]*|#[^)\s]*)(?:\s+"[^"]*")?\)/g)) {
    check(m[1], urlOf(rel, /\.md$/), rel);
  }
}

const cfg = fs.readFileSync(path.join(docs, ".vitepress", "config.mts"), "utf8");
for (const m of cfg.matchAll(/link:\s*'(\/[^'$]*)'/g)) check(m[1], "/", "config.mts");

for (const lang of ["zh-CN", "en", "zh-TW"]) {
  const src = fs.readFileSync(path.join(root, "apps/config/ui/src/locales", `${lang}.js`), "utf8");
  const m = src.match(/"options\.helpOtherIconsUrl":\s*"([^"]+)"/);
  if (!m) {
    problems.push(`${lang}.js: 找不到 options.helpOtherIconsUrl`);
    continue;
  }
  const u = new URL(m[1]);
  check(decodeURIComponent(u.pathname) + u.hash, "/", `${lang}.js options.helpOtherIconsUrl`);
}

console.log(`页面 ${pages.size} 个，md ${mdFiles.length} 个，检查链接 ${checked} 条`);
if (problems.length) {
  console.log(problems.join("\n"));
  process.exit(1);
}
console.log("站内链接与锚点全部有效");
