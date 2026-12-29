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
    <strong>生活工作无缝切换，专业的桌面工作区管理助手</strong>
</div><br>

ZoneDeck（原名 Boss-Key 老板键）是一款免费开源的 Windows 桌面工作区管理工具。按一下热键，选定的窗口就会隐藏并静音，再按一次恢复；也可以把不同场景的窗口分开放，一键切换。

## 功能

- **一键隐藏**：同时隐藏任意数量的窗口或整个程序，恢复时回到原样。
- **工作区**：把工作、游戏、会议的窗口各放一组，切换时收起上一组、放出下一组。
- **窗口组**：独立显示或隐藏的一组窗口，不受工作区切换影响。
- **多种触发方式**：键盘热键、鼠标按键、屏幕四角、空闲自动隐藏。
- **隐藏其他程序的托盘图标**：窗口隐藏后，程序自己创建的托盘图标也一起消失，恢复时还原。
- **附加动作**：隐藏时静音、暂停播放。
- **节省资源**：隐藏期间冻结程序、降低功耗或释放内存。
- **访问密码**：工作区与窗口组可以设密码，验证后才能显示。

界面支持简体中文、English 与繁體中文。

## 应用截图

![ZoneDeck 工作区页](/docs/public/static/v4/workspaces.png)

![ZoneDeck 窗口组页](/docs/public/static/v4/window-groups.png)

![ZoneDeck 窗口绑定页](/docs/public/static/v4/binding.png)

![ZoneDeck 热键页](/docs/public/static/v4/hotkeys.png)

## 下载

从 [Release 页面](https://github.com/IvanHanloth/ZoneDeck/releases) 下载，支持 Windows 10 与 Windows 11：

- **安装版（推荐）**：`ZoneDeck-<版本>-Setup.exe`，按向导安装。
- **便携版**：`ZoneDeck-v<版本>-portable.zip`，解压后运行 `ZoneDeck.exe`。

正在使用 v3 或 Boss-Key 的，请先看[从 v3 升级](https://zonedeck.ivan-hanloth.cn/guide/upgrade-v3)。

## 快速使用

1. 首次启动会打开新手引导，勾选要管理的窗口。
2. 按 `Ctrl + Q` 隐藏，再按一次恢复。双击鼠标中键也可以。
3. 双击托盘图标打开配置界面，右键点击打开菜单。按 `Win + Esc` 退出。

更多用法见[使用文档](https://zonedeck.ivan-hanloth.cn/guide/)：

- [快速上手](https://zonedeck.ivan-hanloth.cn/guide/getting-started)
- [工作区还是窗口组](https://zonedeck.ivan-hanloth.cn/guide/workspaces-and-groups)
- [热键、鼠标与空闲](https://zonedeck.ivan-hanloth.cn/guide/hotkeys)
- [常见问题](https://zonedeck.ivan-hanloth.cn/guide/faq)

## 数据存放与清理

便携版的设置与日志在程序文件夹里，复制整个文件夹就带走了全部设置；文件夹不可写时改存到 `%APPDATA%\ZoneDeck`。安装版一律存到 `%APPDATA%\ZoneDeck`。

删除便携版之前，先退出 ZoneDeck，再在程序文件夹里打开 PowerShell，清理用户目录、开机自启等处的残留：

```powershell
powershell -ExecutionPolicy Bypass -File cleanup.ps1
```

脚本会先列出要删除的内容，等你确认后才执行，最后自行删除程序文件夹即可。安装版直接卸载，不需要运行它。

## 参与开发

构建方法与贡献指南见[开发文档](https://zonedeck.ivan-hanloth.cn/dev/)，问题与建议请提交 [Issue](https://github.com/IvanHanloth/ZoneDeck/issues)。各版本的改动见[更新日志](https://zonedeck.ivan-hanloth.cn/changelog/)。

## 鸣谢

感谢雪藏 HsFreezer 提供的进程冻结实现思路。

## 许可

基于 [GPL-3.0 许可](/LICENSE)发布。v4.0.0-beta.2 及更早版本以 MIT 许可发布，相关声明见 [NOTICE.txt](/NOTICE.txt)。

<p align="center">
<img src="/docs/public/static/logo.svg" width="50px" alt="ZoneDeck logo">
</p>
