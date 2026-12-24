---
title: 打包与发布
description: 用 scripts/package.ps1 在本机打包便携版与安装包，版本号的唯一来源，以及基于 GitHub Actions 的签名与发版流程。
---

# 打包与发布

本章介绍如何在本机打包产物，以及基于 GitHub Actions 的自动化发布流程。

## 本机一键打包

```powershell
# 便携文件夹：前端构建 → 生产编译 → 组装 dist/
powershell -File scripts/package.ps1

# 追加生成安装包（需 Inno Setup 7，未安装时自动安装）
powershell -File scripts/package.ps1 -Installer

# 复用已有前端产物（前端没改时提速）
powershell -File scripts/package.ps1 -SkipFrontend

# 只用现有 dist/ZoneDeck 重打安装包（发版流程签完名后用）
powershell -File scripts/package.ps1 -InstallerOnly

# 卸载程序签名（发版流程用）：先生成待签的 dist/uninstaller/uninst-*.e64，签完名再打安装包
powershell -File scripts/package.ps1 -PrepareUninstaller
powershell -File scripts/package.ps1 -InstallerOnly -SignedUninstaller
```

`package.ps1` 的流程：编译前端（Vite + Svelte）→ 生产编译 Rust workspace（Tauri 构建脚本会把前端 `dist` 内嵌进 `zonedeck-config.exe`）→ 组装便携文件夹 → 可选生成安装包。发布构建一律走这个脚本，不要直接编译 release：漏掉前端构建时，配置程序会内嵌过期的界面。

### 产物结构

便携版与安装包各占 `dist/` 下的一个子目录，互不干扰：

```
dist/
├── ZoneDeck/                    便携版（拷走即用，发布时整个文件夹压成 zip）
│   ├── ZoneDeck.exe               常驻核心（内嵌 DPI/长路径 manifest + 版本信息 + 图标）
│   ├── config.exe                 配置界面（前端已内嵌，自包含）
│   ├── cleanup.ps1                残留数据清理脚本（便携版没有卸载程序）
│   ├── LICENSE.txt
│   ├── NOTICE.txt
│   ├── README.md                  简体中文
│   ├── README.en.md               English
│   └── README.zh-TW.md            繁體中文
└── installer/                   安装包（-Installer 时生成）
    └── ZoneDeck-<版本>-Setup.exe  InnoSetup（安装前自动结束运行中的核心）
```

便携版**无需安装、无外部依赖**（除系统自带的 WebView2）。两个程序通过[数据目录](/dev/architecture#数据目录)下的 `config.json` 与命名管道协作。

三语 README 都要带上：便携版没有安装向导，README 是唯一的随包说明，其中「数据存放与清理」一节交代了程序在用户目录下留了什么、怎么用 `cleanup.ps1` 清掉。

::: danger 便携文件夹里不能出现 installed.marker
程序凭它认出自己是安装版并改用 `%APPDATA%\ZoneDeck`（见[数据目录](/dev/architecture#数据目录)）。该文件由 `.iss` 从脚本目录直取，不经过 `dist\ZoneDeck`——若混进便携包，便携版就不便携了。
:::

安装包默认走**普通权限**安装（`%LocalAppData%\Programs\ZoneDeck`），用户可在向导首屏改选「为所有用户安装」装进 `Program Files`。两种模式下数据都在 `%APPDATA%\ZoneDeck`，不在安装目录里。

安装程序是 64 位的（`SetupArchitecture=x64`）。3.2.0 及以前是 32 位安装模式，按机器安装的登记在注册表的 32 位视图，64 位安装程序默认看不到，`.iss` 的 `[Code]` 为此做了三件事：

- **原地升级**：沿用旧目录（多在 `Program Files (x86)`），不搬进 `Program Files`。自启任务、免确认提权任务与用量上报启动项都记着旧 exe 的绝对路径，换目录会让它们失效。
- **沿用安装范围**：以按用户模式启动、却发现旧的按机器安装时，改以 `/ALLUSERS` 重新启动，避免装出第二份。命令行指定了 `/CURRENTUSER` 时不干预。
- **清理旧的卸载信息**：两种安装模式的卸载日志不能续写，Inno 会另建 `unins001`；装完后删掉 `unins000` 与 32 位视图里的登记，「已安装的应用」里只留一条。

### 安装向导里的隐私声明

许可协议页之后是一页隐私声明（Inno 的 `InfoBeforeFile`，按安装语言各取一份）。正文以文档站的三份 Markdown 为唯一真源：

| 语言      | 原文                      | 生成的纯文本                                                       |
|---------|-------------------------|--------------------------------------------------------------|
| 简体中文    | `docs/privacy.md`       | `.github/inno-script/privacy/PRIVACY.chinesesimplified.txt`  |
| 繁體中文    | `docs/zh-tw/privacy.md` | `.github/inno-script/privacy/PRIVACY.chinesetraditional.txt` |
| English | `docs/en/privacy.md`    | `.github/inno-script/privacy/PRIVACY.english.txt`            |

转换由 `scripts/gen-privacy.ps1` 完成（`package.ps1` 在编译安装包前自动调用），产物不入库。修改隐私声明时只改文档站的三份原文。

::: warning 直接调 ISCC 会编译失败
纯文本不入库，跳过 `package.ps1` 直接跑 `ISCC` 时这三个文件不存在。先执行 `powershell -File scripts/gen-privacy.ps1`。
:::

## 版本号管理

::: info 版本号唯一真源
版本号只写在 `Cargo.toml` 的 `[workspace.package] version` 一处，`Cargo.lock` 跟着它走。其余地方**不再各存一份**，一律在构建时取真实版本号：

| 位置 | 版本号从哪来 |
| --- | --- |
| 两个 exe 的文件版本信息 | `CARGO_PKG_VERSION`（tauri-winres / tauri-build；`tauri.conf.json` 不写 `version` 即回落到 Cargo.toml） |
| 核心清单的 `assemblyIdentity` | `crates/agent/build.rs` 按 `CARGO_PKG_VERSION` 填入（换算成纯数字四段号） |
| 安装包的 `MyAppVersion` | `scripts/package.ps1` 从 `Cargo.toml` 读出后传给 Inno；未传则编译报错，不留过期的默认值 |
| 程序内与上报给 Verhub 的版本 | `env!("CARGO_PKG_VERSION")` |
| 配置文件的 `app_version` | 核心启动时写入 `zonedeck_common::APP_VERSION` |
:::

`scripts/version.ps1` 负责写入与校验：

```powershell
# 把版本号写入 Cargo.toml（并同步 Cargo.lock）
powershell -File scripts/version.ps1 apply 4.0.1

# 校验 Cargo.toml 与该 tag 一致，不一致则失败
powershell -File scripts/version.ps1 check 4.0.1

# 不给 tag 时只回显当前版本号
powershell -File scripts/version.ps1 check

# 打印当前版本号
powershell -File scripts/version.ps1 show
```

支持 semver（如 `4.0.1`、`4.1.0-rc.1`，可带前导 `v`）。带 `-` 的版本视为**预发布**。安装包要求纯数字四段号，会自动换算（`4.1.0-rc.1` → `4.1.0.0`）。

## CI/CD 工作流

工作流位于 `.github/workflows/`。

### `build-test.yml` — 构建与测试

**触发**：任意分支的 PR / push（tag 除外，只改动 `docs/` 或文档部署工作流时不运行），以及手动触发。

**做什么**：版本号一致性检查 → [i18n 一致性检查](/dev/contributing#i18n-一致性检查) → 前端安装 / 测试 / 构建 → `cargo fmt --check` → `cargo clippy` → `cargo test`。不做生产编译，也不上传产物。

同一分支有新推送时会自动取消旧任务（`concurrency` + `cancel-in-progress`）。

### `release.yml` — 一键发版

**触发**：手动（`workflow_dispatch`），输入要发布的版本号。**必须从 `main` 触发**（待发布内容合并进 `main` 之后）——签名凭据所在的
`sign` 环境只放行 `main`，且要求人工批准。

**做什么**：
1. 用 `version.ps1 apply` 把版本号写入 `Cargo.toml` 并同步 `Cargo.lock`；
2. 以 OIDC 身份向 [octo-sts](https://octo-sts.dev) 换取本仓库 `contents:write` 的短期 token；
3. 经 GraphQL `createCommitOnBranch` 把版本号变更提交到触发分支，并打上 `v<版本>` 附注 tag——API 创建的提交由 GitHub 服务端签名，带 **Verified** 徽章；
4. 检出该 tag → 校验 tag 与代码版本一致 → 前端 / Rust 测试；
5. `package.ps1 -SkipFrontend` 组装 `dist/ZoneDeck` → `package.ps1 -PrepareUninstaller` 生成待签的卸载程序 → 给两个 exe 与
   卸载程序加代码签名 → `package.ps1 -InstallerOnly -SignedUninstaller` 把它们打进安装包 → 单独签安装包本身 → 把
   `dist/ZoneDeck` 压成便携 zip；
6. 生成**构建来源证明**（Sigstore attestation）→ 生成发布说明（自动生成的更新日志，末尾附安全提示）→ 创建**草稿** Release 并上传 zip 与安装包。

tag 已存在时跳过第 2、3 步，直接检出该 tag 重新构建——重跑 / 补发就是再次运行并填入同一版本号。

::: tip 卸载程序为什么要单独签
`unins000.exe` 是编译安装包时嵌进去、安装时才生成的，事后签 `Setup.exe` 签不到它。Inno 的外部签名流程是先编译出 `uninst-*.e64`（首次编译就此中止），签好名再编译一次，签名随安装包写进 `unins000.exe`。
:::

::: info 凭据从哪来
仓库不保存任何长期凭据。工作流用 GitHub Actions 的 OIDC 身份向 octo-sts 换取短期 token，放行条件由 `.github/chainguard/tag-release.sts.yaml` 声明（只允许 `main` / `dev` 上的运行），token 在 job 结束时自动吊销。Octo STS App 在分支保护的 bypass 名单中，因此版本号提交无需发版 PR。

提交能带 Verified 徽章，是因为它经 GitHub API 创建、由 GitHub 服务端签名；tag 没有服务端签名机制，是普通附注 tag。

代码签名走 [super-simply-sign](https://github.com/IvanHanloth/super-simply-sign)，证书是 Certum SimplySign（云端签名，无需硬件
token）。账户邮箱与 TOTP 种子存在 `sign` 环境里（`CERTUM_EMAIL` / `CERTUM_OTP`），只有 release job 取得到。job 声明
environment 后，OIDC 的 `sub` 尾段由 `ref:refs/heads/...` 变成 `environment:sign`，所以信任策略两种尾段都放行，分支限制改由
`ref` claim 保证。
:::

### `deploy-docs.yml` — 文档站部署

**触发**：`main` 上涉及文档站的推送（`docs/`、相关脚本与依赖清单）、Release 的发布 / 编辑 / 删除，以及手动触发。

**做什么**：[i18n 一致性检查](/dev/contributing#i18n-一致性检查) → 重新生成 `docs/public/releases.json`（旧版客户端的更新检查数据源，只收录**非草稿** Release）→ VitePress 构建 → 站内链接与锚点检查 → 部署到 GitHub Pages。

::: warning Release 要点了「Publish」才会更新文档站
`release.yml` 建的是**草稿** Release，草稿不发 `published` 事件。必须在网页上点 **Publish release**，才会触发文档站重新部署、把这个版本写进 `releases.json`。
:::

### `issue-title-check.yml` — Issue 标题检查

自动关闭标题仍为模板占位文字的 Issue。

### 发布一个新版本

```
main ──① Release──▶ 版本号提交（Verified）+ v4.0.1 tag ──▶ 构建 + 草稿 Release
                                                              │
                                                              ② Publish
                                                              ▼
                                                    文档站 + releases.json 刷新
```

1. 功能开发完毕，照常把 `dev` 经 PR 合并进 `main`。
2. 在 `main` 上运行 **"Release"**，填入版本号（如 `4.0.1`）。`sign` 环境要求人工批准，去 Actions 页面点 **Review deployments** 放行后工作流才开始运行；随后它把版本号提交与 tag 落在 `main`，完成生产构建，留下一个**草稿** Release。
3. 检查产物与发布说明，点 **Publish release** 正式发布 —— 这一步同时会更新文档站与 `releases.json`。
4. 把 `main` 合回 `dev`（或在下次从 `dev` 开 PR 前先合并 `main`），让版本号提交回到 `dev`。

需要重跑或补发时，再次运行 **"Release"** 并填入同一版本号即可。
