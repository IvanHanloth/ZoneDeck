<p align="center">

![ZoneDeck logo banner](/docs/public/static/banner.svg)

</p>

<h1 align="center">ZoneDeck</h1>

<p align="center">

<img src="https://img.shields.io/github/v/release/IvanHanloth/ZoneDeck?style=flat-square" alt="Github Release Version">
<img src="https://img.shields.io/github/license/IvanHanloth/ZoneDeck?style=flat-square" alt="Github Repo License">
<img src="https://img.shields.io/github/actions/workflow/status/IvanHanloth/ZoneDeck/release.yml?style=flat-square" alt="GitHub Actions Workflow Status">
<img src="https://img.shields.io/badge/Platform-Windows_10\+-cornflowerblue?style=flat-square" alt="Supported Platform">

</p>

<div align="center">
    <h3>
        <a href="https://zonedeck.ivan-hanloth.cn/zh-tw/">專案官網</a>
        <span> • </span>
        <a href="https://zonedeck.ivan-hanloth.cn/zh-tw/guide/">使用說明</a>
        <span> • </span>
        <a href="https://zonedeck.ivan-hanloth.cn/zh-tw/dev/">開發文件</a>
        <span> • </span>
        <a href="https://github.com/IvanHanloth/ZoneDeck/releases">下載位址</a>
    </h3>
</div>

<p align="center">
    <a href="/README.md">简体中文</a>
    <span> • </span>
    <a href="/README.en.md">English</a>
    <span> • </span>
    <strong>繁體中文</strong>
</p>

<div align="center">
    <strong>生活工作無縫切換，專業的桌面工作區管理助手</strong>
</div><br>

ZoneDeck（原名 Boss-Key 老闆鍵）是一款免費開源的 Windows 桌面工作區管理工具。按一下快速鍵，選定的視窗就會隱藏並靜音，再按一次復原；也可以把不同情境的視窗分開放，一鍵切換。

## 功能

- **一鍵隱藏**：同時隱藏任意數量的視窗或整個程式，復原時回到原樣。
- **工作區**：把工作、遊戲、會議的視窗各放一組，切換時收起上一組、放出下一組。
- **視窗組**：獨立顯示或隱藏的一組視窗，不受工作區切換影響。
- **多種觸發方式**：鍵盤快速鍵、滑鼠按鍵、螢幕四角、閒置自動隱藏。
- **隱藏其他程式的通知區域圖示**：視窗隱藏後，程式自己建立的通知區域圖示也一起消失，復原時還原。
- **附加動作**：隱藏時靜音、暫停播放。
- **節省資源**：隱藏期間凍結程式、降低功耗或釋放記憶體。
- **存取密碼**：工作區與視窗組可以設密碼，驗證後才能顯示。

介面支援简体中文、English 與繁體中文。

## 應用程式截圖

![ZoneDeck 工作區頁](/docs/public/static/v4/zh-tw/workspaces.png)

![ZoneDeck 視窗組頁](/docs/public/static/v4/zh-tw/window-groups.png)

![ZoneDeck 視窗綁定頁](/docs/public/static/v4/zh-tw/binding.png)

![ZoneDeck 快速鍵頁](/docs/public/static/v4/zh-tw/hotkeys.png)

## 下載

從 [Release 頁面](https://github.com/IvanHanloth/ZoneDeck/releases) 下載，支援 Windows 10 與 Windows 11：

- **安裝版（建議）**：`ZoneDeck-<版本>-Setup.exe`，依精靈安裝。
- **可攜版**：`ZoneDeck-v<版本>-portable.zip`，解壓縮後執行 `ZoneDeck.exe`。

正在使用 v3 或 Boss-Key 的，請先看[從 v3 升級](https://zonedeck.ivan-hanloth.cn/zh-tw/guide/upgrade-v3)。

## 快速使用

1. 首次啟動會開啟新手引導，勾選要管理的視窗。
2. 按 `Ctrl + Q` 隱藏，再按一次復原。按兩下滑鼠中鍵也可以。
3. 以滑鼠左鍵按兩下通知區域圖示開啟設定介面，按右鍵開啟選單。按 `Win + Esc` 結束。

更多用法見[使用說明](https://zonedeck.ivan-hanloth.cn/zh-tw/guide/)：

- [快速上手](https://zonedeck.ivan-hanloth.cn/zh-tw/guide/getting-started)
- [工作區還是視窗組](https://zonedeck.ivan-hanloth.cn/zh-tw/guide/workspaces-and-groups)
- [快速鍵、滑鼠與閒置](https://zonedeck.ivan-hanloth.cn/zh-tw/guide/hotkeys)
- [常見問題](https://zonedeck.ivan-hanloth.cn/zh-tw/guide/faq)

## 資料存放與清理

可攜版的設定與記錄檔在程式資料夾裡，複製整個資料夾就帶走了全部設定；資料夾不可寫入時改存到 `%APPDATA%\ZoneDeck`。安裝版一律存到 `%APPDATA%\ZoneDeck`。

刪除可攜版之前，先結束 ZoneDeck，再在程式資料夾裡開啟 PowerShell，清理使用者資料夾、開機自動啟動等處的殘留：

```powershell
powershell -ExecutionPolicy Bypass -File cleanup.ps1
```

指令碼會先列出要刪除的內容，等你確認後才執行，最後自行刪除程式資料夾即可。安裝版直接解除安裝，不需要執行它。

## 參與開發

建置方法與貢獻指南見[開發文件](https://zonedeck.ivan-hanloth.cn/zh-tw/dev/)，問題與建議請提交 [Issue](https://github.com/IvanHanloth/ZoneDeck/issues)。各版本的變更見[更新日誌](https://zonedeck.ivan-hanloth.cn/zh-tw/changelog/)。

## 致謝

感謝雪藏 HsFreezer 提供的處理程序凍結實作思路。

## 授權

以 [GPL-3.0 授權條款](/LICENSE)發布。v4.0.0-beta.2 及更早版本以 MIT 授權條款發布，相關聲明見 [NOTICE.txt](/NOTICE.txt)。

<p align="center">
<img src="/docs/public/static/logo.svg" width="50px" alt="ZoneDeck logo">
</p>
