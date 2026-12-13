---
title: 常见问题（v2）
titleTemplate: Boss-Key v2
description: Boss-Key 老板键 v2 常见问题归档：无法检查更新、Windows 7 无法运行、部分游戏窗口无法隐藏，以及如何升级到 ZoneDeck。
editLink: false
---

# Boss-Key v2 常见问题

::: warning 这是旧版文档
本页适用于 Boss-Key v2.1.0。新版本见 [ZoneDeck 常见问题](/guide/faq)。
:::

## 为什么一直没办法检查更新？

v2 从项目原来的 GitHub Pages 地址获取更新信息。项目更名后该地址已经失效，所以 v2 检查不到新版本，需要手动到 [Release 页面](https://github.com/IvanHanloth/ZoneDeck/releases) 下载。

## 为什么在我的电脑上运行不了？

v2 由 Python 3.11 封装，Windows 10 以下的系统可能无法运行。Windows 7 用户可以下载带 `win7` 标识的软件包，或参考[这篇文章](https://blog.ivan-hanloth.cn/archives/664/)。

## 有些游戏窗口藏不住？

v2 的已知问题。新版本可以让后台服务以管理员身份运行，多数以管理员身份运行的程序因此可以隐藏，见[始终以管理员身份运行](/guide/options#始终以管理员身份运行)。

## 怎么升级到新版本？

先备份 `config.json`，再安装 ZoneDeck，步骤见[从 Boss-Key v2 或 v3.0 升级](/guide/upgrade-v3#从-boss-key-v2-或-v3-0-升级)。
