---
title: 开发文档导览
description: 面向开发者与贡献者的文档入口：技术栈、设计目标、阅读顺序，以及配置字段与 IPC 协议等参考资料的位置。
---

# 开发文档

本部分面向**开发者与贡献者**，说明如何在本地运行项目、如何参与贡献，以及系统架构与协议。

::: tip
如果你只是想使用 ZoneDeck，请阅读[使用文档](/guide/)。
:::

## 技术栈概览

| 部分 | 技术 |
| --- | --- |
| 常驻核心 | **Rust**（直接调用 Windows API） |
| 配置界面后端 | **Tauri 2**（Rust） |
| 配置界面前端 | **Svelte 5 + Vite 7** |
| 进程间通信 | **命名管道**（一行一条 JSON） |
| 工程组织 | **Cargo workspace** + pnpm 前端子工程 |
| 打包 | PowerShell 脚本 + Inno Setup 7 |
| 文档站 | VitePress |
| CI/CD | GitHub Actions |

## 设计目标

- **占用低**：核心是原生程序，不带界面框架；配置界面按需打开，关闭即退出。
- **隐藏的窗口不丢**：崩溃日志、崩溃恢复、看门狗三层防线，见[稳定性设计](/dev/architecture#稳定性设计-崩溃自愈三层防线)。
- **只用用户态接口**：不依赖内核驱动，默认以普通权限运行。
- **核心不联网**：检查更新、公告、反馈与匿名统计都由配置程序负责。

## 阅读顺序建议

1. [本地运行](/dev/getting-started)：环境准备与常用命令，先把项目跑起来。
2. [系统架构](/dev/architecture)：双进程 + 命名管道的整体设计，以及工作区、窗口组、访问密码的实现。
3. [前端与配置界面](/dev/frontend)：Svelte / Tauri 部分的选型与结构。
4. [贡献指南](/dev/contributing)与[项目管理策略](/dev/project-management)：参与协作前必读。
5. [测试策略](/dev/testing)与[打包与发布](/dev/release)：质量检查与交付。

参考资料：[配置文件字段](/dev/config-reference)、[IPC 协议](/dev/ipc-protocol)、[文档站维护](/dev/docs-site)。

## 仓库地址

<https://github.com/IvanHanloth/ZoneDeck>
