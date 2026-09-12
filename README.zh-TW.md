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
    <strong>生活工作無縫切換，專業的桌面工作區管理助手</strong><br>

支援多工作區、多視窗隱藏、多處理程序隱藏、自訂快速鍵、隱藏前景視窗、靜音視窗、暫停影片播放、處理程序凍結等超多功能。

超高自訂程度，滿足您的不同隱藏需求。極簡記憶體，背景常駐僅 1M 記憶體佔用。

</div><br>

## 應用程式截圖

![ZoneDeck 視窗綁定頁](/docs/public/static/screenshot-1.png)

![ZoneDeck 快速鍵頁](/docs/public/static/screenshot-2.png)

![ZoneDeck 滑鼠按鍵與四角設定](/docs/public/static/screenshot-3.png)

![ZoneDeck 通用設定頁](/docs/public/static/screenshot-4.png)

## 使用說明

從 v3.0.0 版本開始，每個版本都會提供兩種類型的程式，可以從 [Release 頁面](https://github.com/IvanHanloth/ZoneDeck/releases) 下載：

- installer - 安裝程式（建議），完整封裝的 ZoneDeck 程式安裝程式，提供一鍵安裝、更新、解除安裝，可以更有效率且安全地管理 ZoneDeck 程式
- portable - 可攜版，包含 ZoneDeck 的核心程式和設定程式的壓縮檔，解壓縮後可以執行

部分版本會提供 Windows 7 系統的軟體包，帶有 win7 標示的可以在 Windows 7 系統上執行。

完整的圖文使用說明，請參閱 ZoneDeck [使用說明](https://zonedeck.ivan-hanloth.cn/zh-tw/guide/)。

### 基礎使用

安裝或更新後首次開啟 ZoneDeck，會自動開啟設定介面，可以在其中綁定視窗、修改快速鍵。

日常使用時，以滑鼠右鍵按一下通知區域圖示開啟選單，按「設定」即可開啟設定介面。選單裡還可以隱藏／顯示視窗、開啟視窗復原工具、開關自動隱藏與開機自動啟動、結束核心；工作區不止一個時，選單裡還會列出全部工作區，按一個即切換。

預設兩個快速鍵：`Ctrl + Q` 隱藏／顯示綁定的視窗，`Win + Esc` 關閉核心。設定變更會自動儲存並即時生效。

### 工作區

工作區是一組「一鍵隱藏」的目標：它有自己的視窗綁定、一個可選的直達快速鍵，以及可以單獨設定的隱藏、能效與觸發方式。把工作、遊戲、會議各放進一個工作區，切換時 ZoneDeck 會收起原本那組視窗、放出另一組。一開始只有一個「預設工作區」。

在「工作區」頁右上角新增：空白工作區，或從目前視窗新增。切換工作區可以按工作區卡片上的「啟用」，也可以用它的直達快速鍵、「循環切換工作區」快速鍵或通知區域選單。

「隱藏設定」「能效控制」裡的每一項，以及「滑鼠與閒置」的通道開關與閒置時長，都有全域值：「全域設定」是所有工作區的預設值；在某個工作區裡變更一項，它就成為該工作區的「單獨設定」，不再隨全域變化，隨時可以改回全域。鍵盤快速鍵、滑鼠與四角的手勢、白名單、通用設定對所有工作區一致。

更多用法見[工作區](https://zonedeck.ivan-hanloth.cn/zh-tw/guide/workspaces)。

### 綁定視窗

綁定多個視窗，可以同時隱藏它們，切換情境時不留遺漏。

「視窗綁定」頁左側是「現有視窗」清單，右側是這個工作區的「視窗隱藏」與「處理程序隱藏」規則。在左側勾選要隱藏的視窗，按「新增視窗」依視窗綁定，按「新增處理程序」依它所屬的處理程序綁定；也可以用「指選」直接在螢幕上點一個視窗。選取右側的規則按「移除」即可刪除。

新開啟的視窗沒出現在左側時，重新整理視窗清單。規則也可以寫成標題、處理程序名稱或路徑的正規表示式。

### 修改快速鍵

鍵盤快速鍵都在「快速鍵」頁，分「隱藏與顯示」「工作區」「程式」三組，對所有工作區生效。

按快速鍵旁的編輯按鈕開啟錄製對話方塊，按下的組合會被記錄，按「儲存」寫入，按「清除」把它改回「未設定」。與其他 ZoneDeck 快速鍵重複時會提示，並且無法儲存；組合被其他程式佔用時，可以為它開啟「低階鍵盤掛鉤」繞開佔用。

### 滑鼠與閒置

滑鼠左鍵、中鍵、右鍵、側鍵 1、側鍵 2 都可以觸發隱藏，並可搭配連按次數與輔助按鍵；也可以把滑鼠快速移到螢幕四角觸發。預設開啟滑鼠中鍵雙擊隱藏。

手勢本身在「全域設定 › 滑鼠與閒置」裡設定，對所有工作區一致；每個工作區只決定開不開滑鼠按鍵、螢幕四角這兩個通道，以及閒置多久自動隱藏。

### 介面語言

設定介面與核心的通知區域選單、通知支援**簡體中文、English、繁體中文**。預設跟隨系統顯示語言，也可在「通用設定 › 語言」中手動指定。

### 更多功能

完整功能介紹及使用指南，請參閱 ZoneDeck [使用說明](https://zonedeck.ivan-hanloth.cn/zh-tw/guide/)。

## 資料存放位置與清理

**可攜版**把設定、記錄檔、復原檔與快取放在**程式資料夾裡**，複製走整個資料夾就帶走了全部設定。若該資料夾不可寫入（放在了 `C:\Program Files` 之類的地方，或唯讀媒體上），程式會改存到 `%APPDATA%\ZoneDeck` 並在介面上說明原因。

**安裝版**一律存到 `%APPDATA%\ZoneDeck`：安裝資料夾可能在 `C:\Program Files`，一般權限寫不進去。程式憑安裝程式放的 `installed.marker` 分辨自己是哪一種。

無論哪種，設定介面用到的瀏覽器元件另有一份資料在 `%LOCALAPPDATA%\cn.hanloth.zonedeck.config`，刪程式資料夾清不掉它。隨附有 `cleanup.ps1`，在程式資料夾裡開啟 PowerShell 執行即可：

```powershell
powershell -ExecutionPolicy Bypass -File cleanup.ps1
```

它會列出將要刪除的內容並等你確認，隨後清理 `%LOCALAPPDATA%\cn.hanloth.zonedeck.config`、可能存在的 `%APPDATA%\ZoneDeck`，以及開機自動啟動留下的排程工作 `ZoneDeckAutostart` 與登錄項目 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\ZoneDeck Application`。程式資料夾本身不會被刪，跑完後自行刪除即可。

安裝版不需要這一步：解除安裝程式已經做了同樣的事，並會詢問是否保留設定檔。

## 開發及貢獻指南

有關開發和貢獻的詳細資訊，請參閱 ZoneDeck [開發文件](https://zonedeck.ivan-hanloth.cn/zh-tw/dev/)。

## 鳴謝

感謝雪藏 HsFreezer 提供的處理程序凍結實作思路。

## 更新日誌

完整的更新日誌請參閱 ZoneDeck [更新日誌](https://zonedeck.ivan-hanloth.cn/zh-tw/changelog/)。

<p align="center">
<img src="/docs/public/static/logo.svg" width="50px" alt="ZoneDeck logo">
</p>
