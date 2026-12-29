# 贡献指南

[English](#contributing-guide)

感谢您关注 ZoneDeck。本文件说明参与本项目的基本流程与要求。完整的开发规范请参阅文档站的贡献指南：[简体中文](docs/dev/contributing.md) | [繁體中文](docs/zh-tw/dev/contributing.md) | [English](docs/en/dev/contributing.md)。

## 报告问题与提出建议

请通过 [GitHub Issues](https://github.com/IvanHanloth/ZoneDeck/issues) 报告缺陷或提出功能建议。提交前请先检索是否已有相同议题，并按照模板填写完整信息。

涉及新功能或较大范围的改动，请先创建 Issue 说明方案，经讨论确认后再着手实现。

## 贡献者协议

外部贡献者在其首个 Pull Request 合并前，须签署[《ZoneDeck 个人贡献者著作权转让协议》](CLA.md)。根据该协议，贡献的著作财产权转让给项目所有者，项目所有者有权以任何许可条款使用贡献，包括商业许可和专有许可。

未签署该协议的 Pull Request 不予合并。

## 提交 Pull Request

1. Fork 本仓库，并基于 `dev` 分支创建功能分支。
2. 完成开发，并为新增或修改的逻辑补充测试。
3. 确认以下检查全部通过：

   ```bash
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets -- -D warnings
   pnpm --dir apps/config/ui test
   pnpm --dir apps/config/ui run build
   cargo test --workspace
   pwsh -File scripts/i18n-check.ps1 -SkipVitest
   ```

4. 向 `dev` 分支提交 Pull Request，说明改动内容、原因及验证方式，并关联相关 Issue。
5. 通过代码审查及持续集成检查后，由维护者合并。

每个 Pull Request 应仅包含一项独立的改动。

## 第三方内容

引入第三方代码、素材或其他内容时，须在 Pull Request 中注明来源、权利人及所适用的许可证，并确保该许可证与 GPL-3.0 兼容。

## 许可证

从 4.0 起，本项目依据 [GNU 通用公共许可证第 3 版](LICENSE)（GPL-3.0）分发。版权声明见 [NOTICE.txt](NOTICE.txt)。

---

# Contributing Guide

Thank you for your interest in ZoneDeck. This document describes the basic process and requirements for contributing. For the complete development guidelines, see the [contribution guide](docs/en/dev/contributing.md) on the documentation site.

## Reporting Issues and Suggesting Features

Please use [GitHub Issues](https://github.com/IvanHanloth/ZoneDeck/issues) to report defects or suggest features. Before submitting, search for existing issues on the same subject, and complete the template in full.

For new features or substantial changes, open an issue describing the proposed approach and obtain agreement before starting the implementation.

## Contributor Agreement

External contributors must sign the [ZoneDeck Individual Contributor Assignment Agreement](CLA.md) before their first pull request can be merged. Under that agreement, the economic rights of copyright in contributions are assigned to the project owner, who may use them under any license terms, including commercial and proprietary licenses.

Pull requests from contributors who have not signed the agreement will not be merged.

## Submitting a Pull Request

1. Fork the repository and create a feature branch from `dev`.
2. Complete the change, and add tests for any new or modified logic.
3. Ensure that all of the checks listed in the Chinese section above pass.
4. Open a pull request against `dev`. Describe the change, the reason for it and how it was verified, and link any related issue.
5. A maintainer will merge the pull request once it has passed code review and continuous integration.

Each pull request should contain a single, self-contained change.

## Third-Party Content

When introducing third-party code, assets or other content, state its source, rights holder and applicable license in the pull request, and ensure that the license is compatible with GPL-3.0.

## License

Starting with 4.0, this project is distributed under the [GNU General Public License, version 3](LICENSE) (GPL-3.0). Copyright notices are provided in [NOTICE.txt](NOTICE.txt).
