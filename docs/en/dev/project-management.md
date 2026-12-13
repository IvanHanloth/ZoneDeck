---
title: Project management
description: ZoneDeck's branch model, merge direction, pull request and project conventions, how versions are managed, and where the issue templates live and what they require.
---

# Project management

This page describes ZoneDeck's conventions for branching, merging and project planning.

## Branch model

The repository has two **main branches**:

| Branch | Purpose | Commit rules |
| --- | --- | --- |
| **`main`** | Holds the source of **officially released versions** | **No direct commits.** In principle it only receives merges from `dev`, once a version's features are complete, a release is decided and testing has passed |
| **`dev`** | Holds the source of **everything under development** | **No direct commits.** In principle it only contains features that are complete and tested |

Other branches (`feat/*`, `fix/*`, `doc/*`, and so on) are for day-to-day development and commits; see [Branch naming](/en/dev/contributing#branch-naming).

### Merge direction

```
feat/* · fix/* · doc/* ──PR──▶ dev ──PR (at release time)──▶ main
      (merged after code review)      (merged after testing passes)
```

- New features, bug fixes and so on should be **submitted to `dev` by pull request** and merged after code review.
- Once several features have accumulated and been tested, `dev` is merged into `main` by PR and a release is triggered.

::: tip Why not commit to the main branches directly
Protecting `main` and `dev` keeps unreviewed code out of the stable line, so both branches are buildable and releasable at any moment.
:::

## Pull request conventions

- Keep each PR to one concern, so it is easy to review.
- A PR must pass all CI checks (version consistency, i18n consistency, frontend tests and build, formatting, Clippy, Rust tests).
- Link the relevant issue (for example `Closes #123`) and project.
- Get at least one **code review** before merging.

## Project conventions

Planning is generally tracked with **GitHub Projects**.

::: info Linking all three
Try to link the **issue, pull request and project** to one another for unified tracking:
- The issue describes what to do or what went wrong;
- The PR implements it and references the issue;
- The project board tracks overall progress.
:::

## Versioning and releases

- The **single source of truth** for the version is `[workspace.package] version` in `Cargo.toml`; everywhere else takes it from there at build time.
- Releases are made through a manually triggered GitHub Actions workflow: write the version → tag → build and sign → create a draft Release, which is published after a manual check.
- See [Packaging & releasing](/en/dev/release).

## Issue templates

The repository provides structured templates under `.github/ISSUE_TEMPLATE/`:

- `bug-report.yml`: bug reports;
- `feature-request.yml`: feature requests;
- `config.yml`: configuration of the new-issue page.

Using a template ensures that a report contains enough information to investigate. Issues whose title still contains the template's placeholder text are closed automatically by `issue-title-check.yml`.
