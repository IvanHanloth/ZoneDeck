---
title: Contribution guide
description: How to contribute to ZoneDeck, from branch naming, the pre-submission checklist and code style to three-language strings, the i18n consistency check and opening issues.
---

# Contribution guide

Thank you for contributing to ZoneDeck. Please read the requirements on this page before submitting.

## Contribution workflow

1. **Fork the repository** and clone it locally, or (if you have access) create a branch in the repository.
2. Create a **feature branch** off `dev` (naming below).
3. Finish the work and make sure it **passes the local tests and checks** (see "Pre-submission checklist" below).
4. Open a pull request against the **`dev` branch**, linking the relevant issue / project.
5. It is merged after **code review**. `dev` is merged into `main` when a release is made.

For the full branching and merging strategy, see [Project management](/en/dev/project-management).

## Branch naming

Branch names are not enforced, but for maintainability we **recommend the form `type/feature`**:

| Prefix | Purpose | Example |
| --- | --- | --- |
| `feat/` | New feature | `feat/checkUpdate` |
| `fix/` | Bug fix | `fix/hideWindow` |
| `refactor/` | Refactoring | `refactor/agent` |
| `doc/` | Documentation | `doc/init` |
| `chore/` | Chores / build | `chore/ci` |

::: tip Documentation branches
Use a branch starting with `doc/` for documentation changes (for example `doc/guide-freeze`). The docs site is deployed only after changes are merged into `main`, so preview them locally before merging; see [Docs site](/en/dev/docs-site).
:::

## Pre-submission checklist

Before opening a PR, make sure these checks pass locally:

```bash
# 1. Formatting
cargo fmt --all -- --check

# 2. Static analysis (warnings as errors)
cargo clippy --workspace --all-targets -- -D warnings

# 3. Frontend tests and build
pnpm --dir apps/config/ui test
pnpm --dir apps/config/ui run build

# 4. Rust tests
cargo test --workspace

# 5. Three-language docs, strings and terminology
pwsh -File scripts/i18n-check.ps1 -SkipVitest
```

CI runs the same checks and also verifies the version number. If your change touches packaging, the build scripts or the release profile in `Cargo.toml`, also run `powershell -File scripts/package.ps1` to confirm that the production build succeeds.

::: warning Version consistency
The version lives only in `[workspace.package] version` in `Cargo.toml`, with `Cargo.lock` following it; everywhere else picks it up at build time, so there is nothing to edit by hand. CI verifies this with `scripts/version.ps1 check`. During ordinary feature work you should generally **not** change the version by hand: the release process manages it. See [Packaging & releasing](/en/dev/release).
:::

## Code style

- **Rust**: follow the default `rustfmt` style, with zero `clippy` warnings.
- **Frontend**: Svelte 5 + modern JS. Pure logic goes in `apps/config/ui/src/lib/` with `vitest` tests; UI goes in `apps/config/ui/src/components/`.
- **Commit messages**: prefixes such as `feat: …`, `fix: …`, `doc: …` and `refactor: …` are recommended, mirroring the branch types.

## Testing requirements

- New or changed **pure logic** (configuration, matching, protocol, hotkey parsing, the frontend `lib`, and so on) should come with unit tests.
- For changes to system behavior such as windows, freezing or IPC, add integration tests where possible, or describe the manual verification steps.
- See [Testing strategy](/en/dev/testing).

## User-visible strings

Any new user-visible string must be provided in all three languages, otherwise the tests fail:

- **Settings window**: add the key to `apps/config/ui/src/locales/zh-CN.js` first (the source of truth for strings), then mirror it in `en.js` and `zh-TW.js`.
- **Core** (tray menu / notifications / IPC errors): add a variant to the `Msg` enum in `crates/common/src/i18n/catalog.rs`, provide all three languages, and register it in `ALL_MSGS` in the test module of `i18n/mod.rs`.
- Traditional Chinese uses Taiwanese terminology (視窗, 程式, 檔案, 滑鼠, 快速鍵); do not simply convert Simplified characters to Traditional ones.
- **Logs are not translated** and are always written in Simplified Chinese.

### i18n consistency check

Unit tests can only validate a catalog from the inside (key sets, empty values, placeholders). Cross-file slips are caught by `scripts/i18n-check.ps1`:

| Check | What happens if it slips through |
| --- | --- |
| The docs have the same set of pages in all three languages | A language is missing a page and readers hit a 404 |
| Internal links stay within one language | An English page linking to `/guide/…` drops the reader into Chinese; VitePress's dead-link check cannot see this |
| Every key used in `t("key")` exists | The UI shows the raw key name |
| No dead keys in the catalogs | Strings left behind by removed features pile up |
| Every `Msg` variant is registered in `ALL_MSGS` | That message skips the cross-language check, so a missing translation goes unnoticed |
| UI and docs avoid the wording banned by the glossary | One thing has different names on different pages, and searching the docs for the UI's wording finds nothing |
| The terminology guard's self-test against its own samples | One wrong character in a rule silently disables it, and it stops catching anything |

```bash
# Run the full check manually
pwsh -File scripts/i18n-check.ps1

# Run only the terminology guard's self-test
pwsh -File scripts/i18n-check.ps1 -SelfTest

# Internal links and anchors (build first)
pnpm docs:build && pnpm docs:linkcheck
```

The repository ships a `pre-commit` hook that checks only what is relevant to the staged changes:

1. If `.rs` files are staged, it runs `cargo fmt --all` and stages the formatted files again. The commit is aborted if a staged `.rs` file also has unstaged changes.
2. It runs the i18n consistency check.

**Enable it once per clone**:

```bash
git config core.hooksPath .githooks
```

Use `git commit --no-verify` to skip it when you really need to.

## Opening an issue

The repository provides issue templates:

- **Bug report**: include the ZoneDeck version, your Windows version, reproduction steps and logs.
- **Feature request**: describe the use case and the expected behavior.

Write a title that states the specific problem. Issues whose title still contains the template's placeholder text are closed automatically.

Where possible, link the **issue, pull request and project** together for unified tracking (see [Project management](/en/dev/project-management)).

## License

This project is released under the **GPL-3.0** license.

### Contributor agreement

External contributors must sign the [ZoneDeck Individual Contributor Assignment Agreement](https://github.com/IvanHanloth/ZoneDeck/blob/main/CLA.md) before their first pull request can be merged. Under that agreement, the economic rights of copyright in contributions are assigned to the project owner, who may use them under any license terms, including commercial and proprietary licenses. Contributors may continue to use the project under its public license.

When submitting your first pull request, follow the link provided by the CLA check and sign with your GitHub account. Each version of the agreement needs to be signed only once. Pull requests from contributors who have not signed will not be merged.

- **Work for an employer**: where an employer or other third party holds rights in a contribution, its written authorization must be obtained in advance.
- **Third-party content**: state its source, rights holder and applicable license in the pull request, and ensure that the license is compatible with GPL-3.0.
