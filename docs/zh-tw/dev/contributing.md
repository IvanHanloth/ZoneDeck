---
title: 貢獻指南
description: 參與 ZoneDeck 開發的流程與要求：分支命名、提交前檢查清單、程式碼風格、三語文案、i18n 一致性檢查與 Issue 提交方式。
---

# 貢獻指南

感謝你為 ZoneDeck 貢獻程式碼。提交前請先閱讀本頁的要求。

## 貢獻流程

1. **Fork 儲存庫**並複製到本機，或（有權限時）在儲存庫內建立分支。
2. 從 `dev` 分支切出**功能分支**進行開發（分支命名見下文）。
3. 完成開發並**通過本機測試與檢查**（見下文「提交前檢查清單」）。
4. 向 **`dev` 分支**發起 Pull Request，關聯相關 Issue／Project。
5. 經過**程式碼審查**後合併。正式發布時再由 `dev` 統一合併至 `main`。

分支與合併的完整策略見 [專案管理策略](/zh-tw/dev/project-management)。

## 分支命名

分支命名沒有強制規範，但為便於維護，**建議使用 `類型/功能` 的形式**：

| 類型前綴 | 用途 | 範例 |
| --- | --- | --- |
| `feat/` | 新功能 | `feat/checkUpdate` |
| `fix/` | Bug 修復 | `fix/hideWindow` |
| `refactor/` | 重構 | `refactor/agent` |
| `doc/` | 文件 | `doc/init` |
| `chore/` | 雜項／建置 | `chore/ci` |

::: tip 文件相關分支
文件相關的改動請使用 `doc/` 開頭的分支（如 `doc/guide-freeze`）。文件站只在改動合併進 `main` 後部署，合併前請在本機預覽，詳見[文件站維護](/zh-tw/dev/docs-site)。
:::

## 提交前檢查清單

提交 PR 前，請確保本機通過以下檢查：

```bash
# 1. 格式
cargo fmt --all -- --check

# 2. 靜態檢查（warning 視為 error）
cargo clippy --workspace --all-targets -- -D warnings

# 3. 前端測試與建置
pnpm --dir apps/config/ui test
pnpm --dir apps/config/ui run build

# 4. Rust 測試
cargo test --workspace

# 5. 三語文件、文案與術語
pwsh -File scripts/i18n-check.ps1 -SkipVitest
```

CI 執行同樣的檢查，另外驗證版本號。改動涉及打包、建置指令碼或 `Cargo.toml` 的 release profile 時，再用 `powershell -File scripts/package.ps1` 確認生產建置能通過。

::: warning 版本號一致性
版本號只寫在 `Cargo.toml` 的 `[workspace.package] version`，`Cargo.lock` 跟著它走；其餘地方建置時自動取用，無需手改。CI 會用 `scripts/version.ps1 check` 驗證。日常功能開發一般**不要**手動改版本號——版本號由發布流程統一管理，詳見 [打包與發布](/zh-tw/dev/release)。
:::

## 程式碼風格

- **Rust**：遵循 `rustfmt` 預設風格；`clippy` 零警告。
- **前端**：Svelte 5 + 現代 JS；純邏輯放入 `apps/config/ui/src/lib/` 並配套 `vitest` 測試，介面放入 `apps/config/ui/src/components/`。
- **提交訊息**：建議使用類似 `feat: …`、`fix: …`、`doc: …`、`refactor: …` 的前綴，與分支類型呼應。

## 測試要求

- 新增／修改**純邏輯**（設定、比對、協定、快速鍵解析、前端 lib 等）應補充單元測試。
- 涉及視窗／凍結／IPC 等系統行為的改動，盡量補充對應的整合測試或說明手動驗證步驟。
- 詳見 [測試策略](/zh-tw/dev/testing)。

## 使用者可見文案

新增任何使用者可見文案都必須補齊三種語言，否則測試不通過：

- **設定介面**：先在 `apps/config/ui/src/locales/zh-CN.js`（文案基準）加鍵，再同步 `en.js` 與 `zh-TW.js`。
- **核心**（通知區域選單／通知／IPC 錯誤）：在 `crates/common/src/i18n/catalog.rs` 的 `Msg` 列舉加變體，補齊三種語言，並登記到 `i18n/mod.rs` 測試模組的 `ALL_MSGS`。
- 繁體中文使用台灣用語（如「視窗」「程式」「檔案」「滑鼠」「快速鍵」），不要只做簡繁字形轉換。
- **記錄檔不翻譯**，一律使用簡體中文。

### i18n 一致性檢查

單元測試只能驗證 catalog 內部（鍵集、空值、佔位符），跨檔案的疏漏由 `scripts/i18n-check.ps1` 把關：

| 檢查項 | 漏掉會怎樣 |
| --- | --- |
| 文件三語頁面集一致 | 某語言少一頁，讀者點進去 404 |
| 站內連結不跨語言 | 英文頁連到 `/guide/…` 會把讀者甩回中文頁；VitePress 的死連結檢查發現不了 |
| `t("鍵")` 引用的鍵存在 | 介面直接顯示原始鍵名 |
| catalog 無死鍵 | 刪功能時殘留的文案越積越多 |
| `Msg` 變體已登記進 `ALL_MSGS` | 該條文案跳過跨語言驗證，漏譯不會被發現 |
| 介面與文件不出現術語表的禁用寫法 | 同一個東西在不同頁面叫不同名字，使用者照介面的說法在文件裡搜不到 |
| 術語守衛自己的樣本自測 | 規則寫錯一個字元就靜默失效，之後什麼也擋不住 |

```bash
# 手動全量檢查
pwsh -File scripts/i18n-check.ps1

# 只跑術語守衛的自測
pwsh -File scripts/i18n-check.ps1 -SelfTest

# 站內連結與錨點（需先建置）
pnpm docs:build && pnpm docs:linkcheck
```

儲存庫帶了 `pre-commit` 掛鉤，只檢查與本次暫存內容相關的部分：

1. 暫存了 `.rs` 檔案時執行 `cargo fmt --all`，並把格式化後的檔案重新暫存。已暫存的 `.rs` 檔案若還有未暫存的改動，提交會中止。
2. 執行 i18n 一致性檢查。

**每個複製的儲存庫需啟用一次**：

```bash
git config core.hooksPath .githooks
```

確有需要時用 `git commit --no-verify` 跳過。

## 提交 Issue

儲存庫提供了 Issue 範本：

- **Bug 回報**：請附版本號、系統版本、重現步驟與記錄檔。
- **功能建議**：請描述使用情境與期望行為。

標題請寫明具體問題。標題仍保留範本佔位文字的 Issue 會被自動關閉。

盡量將 **Issue–Pull Request–Project** 三者關聯，方便統一管理（見 [專案管理策略](/zh-tw/dev/project-management)）。

## 授權

本專案基於 **GPL-3.0** 授權條款發布。

### 貢獻者協議

外部貢獻者在其首個 Pull Request 合併前，須簽署[《ZoneDeck 個人貢獻者著作權轉讓協議》](https://github.com/IvanHanloth/ZoneDeck/blob/main/CLA.md)。依據該協議，貢獻的著作財產權轉讓給專案所有者，專案所有者有權以任何授權條款使用貢獻，包括商業授權和專有授權。貢獻者仍可依據本專案的公開授權條款使用本專案。

首次提交 Pull Request 時，請透過 CLA 檢查提供的連結，使用 GitHub 帳號完成簽署；同一版本的協議只需簽署一次。未簽署協議的 Pull Request 不予合併。

- **職務成果**：雇主或其他第三方對貢獻享有權利的，須事先取得其書面授權。
- **第三方內容**：須在 Pull Request 中註明來源、權利人及所適用的授權條款，並確保該授權條款與 GPL-3.0 相容。
