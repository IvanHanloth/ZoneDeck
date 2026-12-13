// 文档站内链接、锚点与资源检查：以 VitePress 构建产物里的实际 id 为准。
// 链接来源是仓库里的 md（正文、frontmatter、引用式定义、裸 HTML）、config.mts、
// 主题组件与三份 locale；changelog 的动态路由页由 Release 正文现拉，不在其中。
// 用法：node scripts/linkcheck.mjs [仓库根目录]，需先跑 pnpm docs:build。
import fs from "node:fs";
import path from "node:path";

const root = process.argv[2] ?? path.resolve(import.meta.dirname, "..");
const docs = path.join(root, "docs");
const dist = path.join(docs, ".vitepress", "dist");
const pub = path.join(docs, "public");
const theme = path.join(docs, ".vitepress", "theme");

if (!fs.existsSync(dist)) {
  console.error("找不到构建产物，请先运行 pnpm docs:build");
  process.exit(1);
}

function walk(dir, pred, skip = new Set(), out = []) {
  if (!fs.existsSync(dir)) return out;
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) {
      if (!skip.has(e.name)) walk(p, pred, skip, out);
    } else if (pred(p)) out.push(p);
  }
  return out;
}

const RESOURCE = /\.(png|svg|jpe?g|gif|webp|ico|json|pdf|zip|txt|xml|woff2?|mp4|webm)$/i;
const EXTERNAL = /^(?:[a-z][a-z0-9+.-]*:|\/\/)/i;

// 一次扫描完成反转义：逐个 replace 会把 &amp;lt; 这样的文本多解一层。
const ENTITIES = { "&amp;": "&", "&quot;": '"', "&#39;": "'", "&lt;": "<", "&gt;": ">" };
const decodeEntities = (s) => s.replace(/&(?:amp|quot|#39|lt|gt);/g, (m) => ENTITIES[m]);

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

// 源文件比产物新时，锚点会对不上，报出来的问题真假难辨。
const srcFiles = [
  ...walk(docs, (p) => /\.md$/.test(p), new Set(["node_modules", "dist"])),
  ...walk(theme, () => true),
  path.join(docs, ".vitepress", "config.mts"),
];
const newest = Math.max(...srcFiles.filter(fs.existsSync).map((f) => fs.statSync(f).mtimeMs));
if (newest > fs.statSync(path.join(dist, "index.html")).mtimeMs) {
  console.error("构建产物早于源文件，请先运行 pnpm docs:build");
  process.exit(1);
}

const resolvePage = (p) => (pages.has(p) ? p : pages.has(p + "/") ? p + "/" : null);

// 相对链接以所在页面为基准；顺带去掉 .md 后缀与 index。
function absolutize(p, fromUrl) {
  if (p.startsWith("/")) return p;
  const base = fromUrl.endsWith("/") ? fromUrl : path.posix.dirname(fromUrl) + "/";
  let url = path.posix.normalize(base + p);
  if (url.endsWith(".md")) url = url.slice(0, -3);
  if (url === "/index") return "/";
  if (url.endsWith("/index")) url = url.slice(0, -"index".length);
  return url;
}

const problems = [];
let checked = 0;
function check(link, fromUrl, where) {
  if (!link || EXTERNAL.test(link)) return;
  checked++;
  let [p, hash] = link.split("#");
  p = p === "" ? fromUrl : absolutize(p, fromUrl);
  if (RESOURCE.test(p)) {
    if (!fs.existsSync(path.join(pub, p))) problems.push(`${where}: 资源不存在 ${link}`);
    return;
  }
  const page = resolvePage(p);
  if (!page) return problems.push(`${where}: 页面不存在 ${link}`);
  if (hash && !pages.get(page).has(decodeURIComponent(hash))) {
    problems.push(`${where}: 锚点不存在 ${link}`);
  }
}

// md 正文的行内链接、引用式定义与裸 HTML 属性。
function scanMarkdown(text, fromUrl, where) {
  const body = text.replace(/```[\s\S]*?```/g, "").replace(/`[^`\n]*`/g, "");
  for (const m of body.matchAll(/\]\(([^)\s]*)(?:\s+"[^"]*")?\)/g)) check(m[1], fromUrl, where);
  for (const m of body.matchAll(/^\[[^\]]+\]:\s*(\S+)/gm)) check(m[1], fromUrl, where);
  for (const m of body.matchAll(/<[a-z][^>]*\s(?:href|src)="([^"]*)"/gi)) check(m[1], fromUrl, where);
}

// frontmatter 里的链接：首页 hero 按钮与 features 卡片。
function scanFrontmatter(text, fromUrl, where) {
  const m = text.match(/^---\r?\n([\s\S]*?)\r?\n---/);
  if (!m) return;
  for (const hit of m[1].matchAll(/^\s*-?\s*link:\s*["']?([^"'\s]+)["']?\s*$/gm)) {
    check(hit[1], fromUrl, `${where} frontmatter`);
  }
}

const mdFiles = walk(docs, (p) => p.endsWith(".md"), new Set([".vitepress", "node_modules", "public"]));
for (const f of mdFiles) {
  const rel = path.relative(docs, f).replace(/\\/g, "/");
  if (rel.includes("[")) continue;
  const text = fs.readFileSync(f, "utf8");
  const url = urlOf(rel, /\.md$/);
  scanFrontmatter(text, url, rel);
  scanMarkdown(text, url, rel);
}

// 导航与侧边栏的 link、head 里的图标与站点 logo。
const cfg = fs.readFileSync(path.join(docs, ".vitepress", "config.mts"), "utf8");
for (const m of cfg.matchAll(/(?:link|logo|src|href|content):\s*(['"])(\/[^'"$]*)\1/g)) {
  check(m[2], "/", "config.mts");
}

// 主题组件里的站内链接与资源。
for (const f of walk(theme, (p) => /\.(vue|ts|js|mts)$/.test(p))) {
  const rel = path.relative(docs, f).replace(/\\/g, "/");
  const text = fs.readFileSync(f, "utf8");
  for (const m of text.matchAll(/(?:href|src|to)="(\/[^"]*)"/g)) check(m[1], "/", rel);
  for (const m of text.matchAll(/(['"])(\/static\/[^'"]*)\1/g)) check(m[2], "/", rel);
}

for (const lang of ["zh-CN", "en", "zh-TW"]) {
  const src = fs.readFileSync(path.join(root, "apps/config/ui/src/locales", `${lang}.js`), "utf8");
  const m = src.match(/"hide\.helpOtherIconsUrl":\s*"([^"]+)"/);
  if (!m) {
    problems.push(`${lang}.js: 找不到 hide.helpOtherIconsUrl`);
    continue;
  }
  const u = new URL(m[1]);
  check(decodeURIComponent(u.pathname) + u.hash, "/", `${lang}.js hide.helpOtherIconsUrl`);
}

console.log(`页面 ${pages.size} 个，md ${mdFiles.length} 个，检查链接 ${checked} 条`);
if (problems.length) {
  console.log(problems.join("\n"));
  process.exit(1);
}
console.log("站内链接与锚点全部有效");
