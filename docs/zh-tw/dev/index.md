---
title: 開發文件導覽
description: 面向開發者與貢獻者的文件入口：技術堆疊、設計目標、閱讀順序，以及設定檔欄位與 IPC 協定等參考資料的位置。
---

# 開發文件

本部分面向**開發者與貢獻者**，說明如何在本機執行專案、如何參與貢獻，以及系統架構與協定。

::: tip
如果你只是想使用 ZoneDeck，請閱讀[使用說明](/zh-tw/guide/)。
:::

## 技術堆疊概覽

| 部分 | 技術 |
| --- | --- |
| 常駐核心 | **Rust**（直接呼叫 Windows API） |
| 設定介面後端 | **Tauri 2**（Rust） |
| 設定介面前端 | **Svelte 5 + Vite 7** |
| 處理程序間通訊 | **具名管道**（一行一條 JSON） |
| 工程組織 | **Cargo workspace** + pnpm 前端子專案 |
| 打包 | PowerShell 指令碼 + Inno Setup 7 |
| 文件站 | VitePress |
| CI/CD | GitHub Actions |

## 設計目標

- **佔用低**：核心是原生程式，不帶介面框架；設定介面需要時才開啟，關閉即結束。
- **隱藏的視窗不會遺失**：當機記錄、當機復原、看門狗三層防線，見[穩定性設計](/zh-tw/dev/architecture#穩定性設計-當機自癒三層防線)。
- **只用使用者模式介面**：不依賴核心模式驅動程式，預設以一般權限執行。
- **核心不連網**：檢查更新、公告、意見回饋與匿名統計都由設定程式負責。

## 閱讀順序建議

1. [本機執行](/zh-tw/dev/getting-started)：環境準備與常用命令，先把專案跑起來。
2. [系統架構](/zh-tw/dev/architecture)：雙處理程序 + 具名管道的整體設計，以及工作區、視窗組、存取密碼的實作。
3. [前端與設定介面](/zh-tw/dev/frontend)：Svelte／Tauri 部分的選型與結構。
4. [貢獻指南](/zh-tw/dev/contributing)與[專案管理策略](/zh-tw/dev/project-management)：參與協作前必讀。
5. [測試策略](/zh-tw/dev/testing)與[打包與發布](/zh-tw/dev/release)：品質檢查與交付。

參考資料：[設定檔欄位](/zh-tw/dev/config-reference)、[IPC 協定](/zh-tw/dev/ipc-protocol)、[文件站維護](/zh-tw/dev/docs-site)。

## 儲存庫位址

<https://github.com/IvanHanloth/ZoneDeck>
