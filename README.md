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
        <a href="https://zonedeck.ivan-hanloth.cn/">项目官网</a>
        <span> • </span>
        <a href="https://zonedeck.ivan-hanloth.cn/guide/">使用文档</a>
        <span> • </span>
        <a href="https://zonedeck.ivan-hanloth.cn/dev/">开发文档</a>
        <span> • </span>
        <a href="https://github.com/IvanHanloth/ZoneDeck/releases">下载地址</a>
    </h3>
</div>

<p align="center">
    <strong>简体中文</strong>
    <span> • </span>
    <a href="/README.en.md">English</a>
    <span> • </span>
    <a href="/README.zh-TW.md">繁體中文</a>
</p>

<div align="center">
    <strong>生活工作无缝切换，专业的桌面工作区管理助手</strong><br>

支持多工作区、多窗口隐藏、多进程隐藏、自定义热键、隐藏前台窗口、静音窗口、暂停视频播放、进程冻结等超多功能。

超高自定义度，满足你的不同隐藏需求。极简内存，后台常驻仅 1M 内存占用。

</div><br>

## 应用截图

![ZoneDeck 窗口绑定页](/docs/public/static/screenshot-1.png)

![ZoneDeck 热键页](/docs/public/static/screenshot-2.png)

![ZoneDeck 鼠标按键与四角设置](/docs/public/static/screenshot-3.png)

![ZoneDeck 通用设置页](/docs/public/static/screenshot-4.png)

## 使用说明

从v3.0.0版本开始，每个版本都会提供两种类型的程序，可以从[Release页面](https://github.com/IvanHanloth/ZoneDeck/releases)下载

- installer - 安装程序（推荐），完整封装的 ZoneDeck 程序安装程序，提供一键安装、更新、卸载，可以更高效安全的管理 ZoneDeck 程序
- portable - 便携版，包含 ZoneDeck 的核心程序和配置程序的压缩包，解压后可以运行

部分版本会提供win7系统的软件包，带有win7标识的可以在Windows 7系统上运行

完整的图文使用说明，请参阅 ZoneDeck [使用文档](https://zonedeck.ivan-hanloth.cn/guide)

### 基础使用

安装或更新后首次打开 ZoneDeck，会自动弹出配置界面，可以在其中绑定窗口、修改热键。

日常使用时，右键点击托盘图标打开菜单，点「设置」打开配置界面。菜单里还可以隐藏 / 显示窗口、打开窗口恢复工具、开关自动隐藏与开机自启、退出核心；工作区不止一个时，菜单里还会列出全部工作区，点一个即切换。

预置两个热键：`Ctrl + Q` 隐藏 / 显示绑定的窗口，`Win + Esc` 关闭核心。配置改动自动保存并即时生效。

### 工作区

工作区是一组「一键隐藏」的目标：它有自己的窗口绑定、一个可选的直达热键，以及可以单独设置的隐藏、能效与触发方式。把工作、游戏、会议各放进一个工作区，切换时 ZoneDeck 会收起原来那组窗口、放出另一组。初始只有一个「默认工作区」。

在「工作区」页右上角新建：空白工作区，或从当前窗口新建。切换工作区可以点工作区卡片上的「启用」，也可以用它的直达热键、「循环切换工作区」热键或托盘菜单。

「隐藏设置」「能效控制」里的每一项，以及「鼠标与空闲」的通道开关与空闲时长，都有全局值：「全局配置」是所有工作区的默认值；在某个工作区里改动一项，它就成为该工作区的「单独设置」，不再随全局变化，随时可以改回全局。键盘热键、鼠标与四角的手势、白名单、通用设置对所有工作区一致。

更多用法见[工作区](https://zonedeck.ivan-hanloth.cn/guide/workspaces)。

### 绑定窗口

绑定多个窗口，可以同时隐藏它们，切换场景时不留遗漏。

「窗口绑定」页左侧是「现有窗口」列表，右侧是这个工作区的「窗口隐藏」与「进程隐藏」规则。在左侧勾选要隐藏的窗口，点「添加窗口」按窗口绑定，点「添加进程」按它所属的进程绑定；也可以用「指选」直接在屏幕上点一个窗口。选中右侧的规则点「移除」即可删除。

新打开的窗口没出现在左侧时，刷新窗口列表。规则也可以写成标题、进程名或路径的正则。

### 修改热键

键盘热键都在「热键」页，分「隐藏与显示」「工作区」「程序」三组，对所有工作区生效。

点热键旁的编辑按钮打开录制对话框，按下的组合会被记录，点「保存」写入，点「清除」把它改回「未设置」。与其他 ZoneDeck 热键重复时会提示，并且不能保存；组合被别的程序占用时，可以为它开启「低级键盘钩子」绕开占用。

### 鼠标与空闲

鼠标左键、中键、右键、侧键 1、侧键 2 都可以触发隐藏，可搭配连击次数与修饰键；也可以把鼠标快速移到屏幕四角触发。默认开启鼠标中键双击隐藏。

手势本身在「全局配置 › 鼠标与空闲」里设置，对所有工作区一致；每个工作区只决定开不开鼠标按键、屏幕四角这两个通道，以及空闲多久自动隐藏。

### 界面语言

配置界面与核心的托盘菜单、通知支持**简体中文、English、繁體中文**。默认跟随系统显示语言，也可在「通用设置 › 语言」中手动指定。

### 更多功能

完整功能介绍及使用指南，请参阅 ZoneDeck [使用文档](https://zonedeck.ivan-hanloth.cn/guide)

## 数据存放位置与清理

**便携版**把配置、日志、恢复文件与缓存放在**程序文件夹里**，拷走整个文件夹就带走了全部设置。若该文件夹不可写（放在了 `C:\Program Files` 之类的地方，或只读介质上），程序会改存到 `%APPDATA%\ZoneDeck` 并在界面上说明原因。

**安装版**一律存到 `%APPDATA%\ZoneDeck`：安装目录可能在 `C:\Program Files`，普通权限写不进去。程序凭安装包放的 `installed.marker` 分辨自己是哪一种。

无论哪种，配置界面用到的浏览器组件另有一份数据在 `%LOCALAPPDATA%\cn.hanloth.zonedeck.config`，删程序文件夹清不掉它。随包附有 `cleanup.ps1`，在程序目录里打开 PowerShell 执行即可：

```powershell
powershell -ExecutionPolicy Bypass -File cleanup.ps1
```

它会列出将要删除的内容并等你确认，随后清理 `%LOCALAPPDATA%\cn.hanloth.zonedeck.config`、可能存在的 `%APPDATA%\ZoneDeck`，以及开机自启留下的计划任务 `ZoneDeckAutostart` 和注册表项 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\ZoneDeck Application`。程序文件夹本身不会被删，跑完后自行删除即可。

安装版无需这一步：卸载程序已经做了同样的事，并会询问是否保留配置文件。

## 开发及贡献指南

有关开发和贡献的详细信息，请参阅 ZoneDeck [开发文档](https://zonedeck.ivan-hanloth.cn/dev)

## 鸣谢

感谢雪藏HsFreezer提供的进程冻结实现思路

## 更新日志

完整的更新日志请参阅 ZoneDeck [更新日志](https://zonedeck.ivan-hanloth.cn/changelog)

<p align="center">
<img src="/docs/public/static/logo.svg" width="50px" alt="ZoneDeck logo">
</p>
