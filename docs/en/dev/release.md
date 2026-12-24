---
title: Packaging & releasing
description: Build the portable edition and the installer locally with scripts/package.ps1, learn where the version number comes from, and follow the signing and release process on GitHub Actions.
---

# Packaging & releasing

This page covers building artifacts locally and the automated release process based on GitHub Actions.

## One-shot local packaging

```powershell
# Portable folder: build the frontend → production build → assemble dist/
powershell -File scripts/package.ps1

# Also produce the installer (needs Inno Setup 7, installed automatically if missing)
powershell -File scripts/package.ps1 -Installer

# Reuse the existing frontend output (faster when the frontend is unchanged)
powershell -File scripts/package.ps1 -SkipFrontend

# Only rebuild the installer from the existing dist/ZoneDeck (used after signing in the release flow)
powershell -File scripts/package.ps1 -InstallerOnly

# Uninstaller signing (release flow): first produce dist/uninstaller/uninst-*.e64 to be signed, then build the installer once it is signed
powershell -File scripts/package.ps1 -PrepareUninstaller
powershell -File scripts/package.ps1 -InstallerOnly -SignedUninstaller
```

What `package.ps1` does: build the frontend (Vite + Svelte) → production-build the Rust workspace (the Tauri build script embeds the frontend `dist` into `zonedeck-config.exe`) → assemble the portable folder → optionally produce the installer. Always make release builds through this script rather than compiling in release mode directly: if the frontend build is skipped, the settings app embeds a stale UI.

### Artifact layout

The portable edition and the installer each have their own subfolder of `dist/` and do not interfere with each other:

```
dist/
├── ZoneDeck/                    Portable edition (copy and run; the whole folder is zipped for release)
│   ├── ZoneDeck.exe               Resident core (embedded DPI/long-path manifest + version info + icon)
│   ├── config.exe                 Settings window (frontend embedded; self-contained)
│   ├── cleanup.ps1                Leftover-data cleanup script (the portable edition has no uninstaller)
│   ├── LICENSE.txt
│   ├── NOTICE.txt
│   ├── README.md                  Simplified Chinese
│   ├── README.en.md               English
│   └── README.zh-TW.md            Traditional Chinese
└── installer/                   Installer (produced with -Installer)
    └── ZoneDeck-<version>-Setup.exe  Inno Setup (ends a running core automatically before installing)
```

The portable edition **needs no installation and has no external dependencies** (apart from the WebView2 that comes with Windows). The two programs cooperate through `config.json` in the [data folder](/en/dev/architecture#data-folder) and a named pipe.

All three READMEs must be included: the portable edition has no installation wizard, so the README is the only documentation in the package. Its "Where data is stored, and cleaning up" section explains what the program leaves in the user folder and how to clear it with `cleanup.ps1`.

::: danger installed.marker must never appear in the portable folder
The program uses this file to recognize that it is the installed edition and to use `%APPDATA%\ZoneDeck` instead (see [Data folder](/en/dev/architecture#data-folder)). The `.iss` takes the file straight from the script folder, without going through `dist\ZoneDeck`. If it slipped into the portable package, the portable edition would no longer be portable.
:::

The installer uses **standard privileges** by default (`%LocalAppData%\Programs\ZoneDeck`); on the wizard's first page, users can choose "Install for all users" instead, which installs into `Program Files`. Either way the data is in `%APPDATA%\ZoneDeck`, not in the installation folder.

The installer is 64-bit (`SetupArchitecture=x64`). Up to 3.2.0 it ran in 32-bit install mode, and per-machine installations were registered in the 32-bit view of the registry, which a 64-bit installer does not look at by default. The `[Code]` section of the `.iss` therefore does three things:

- **Upgrades in place**: the old folder (usually in `Program Files (x86)`) is kept rather than moved to `Program Files`. The autostart task, the prompt-free elevation task and the usage-report startup entry all store the absolute path of the old exe, and would stop working if the folder changed.
- **Keeps the installation scope**: when started in per-user mode with an old per-machine installation present, it restarts itself with `/ALLUSERS` so that no second copy is installed. It does not step in when `/CURRENTUSER` is given on the command line.
- **Cleans up the old uninstall information**: the uninstall logs of the two install modes cannot be continued, so Inno creates a new `unins001`. After installation, `unins000` and the entry in the 32-bit view are deleted, leaving a single entry under "Installed apps".

### The privacy statement in the setup wizard

The license agreement page is followed by a privacy statement page (Inno's `InfoBeforeFile`, one file per installer language). The three Markdown files on the docs site are the single source of truth for its text:

| Language            | Source                  | Generated plain text                                         |
|---------------------|-------------------------|--------------------------------------------------------------|
| Simplified Chinese  | `docs/privacy.md`       | `.github/inno-script/privacy/PRIVACY.chinesesimplified.txt`  |
| Traditional Chinese | `docs/zh-tw/privacy.md` | `.github/inno-script/privacy/PRIVACY.chinesetraditional.txt` |
| English             | `docs/en/privacy.md`    | `.github/inno-script/privacy/PRIVACY.english.txt`            |

`scripts/gen-privacy.ps1` does the conversion (`package.ps1` calls it automatically before compiling the installer), and its output is not committed. To change the privacy statement, edit only the three source files on the docs site.

::: warning Calling ISCC directly fails to compile
The plain-text files are not committed, so if you skip `package.ps1` and run `ISCC` directly, these three files do not exist. Run `powershell -File scripts/gen-privacy.ps1` first.
:::

## Version management

::: info The single source of truth for the version
The version is written in exactly one place, `[workspace.package] version` in `Cargo.toml`, with `Cargo.lock` following it. Nowhere else **keeps its own copy**; everything else takes the real version at build time:

| Place | Where the version comes from |
| --- | --- |
| File version info of both exes | `CARGO_PKG_VERSION` (tauri-winres / tauri-build; leaving `version` out of `tauri.conf.json` falls back to Cargo.toml) |
| `assemblyIdentity` in the core's manifest | Filled in by `crates/agent/build.rs` from `CARGO_PKG_VERSION` (converted to a numeric four-part version) |
| The installer's `MyAppVersion` | Read from `Cargo.toml` by `scripts/package.ps1` and passed to Inno; compilation fails if it is not passed, so there is no default to go stale |
| The version shown in the app and reported to Verhub | `env!("CARGO_PKG_VERSION")` |
| `app_version` in the configuration file | `zonedeck_common::APP_VERSION`, written by the core on startup |
:::

`scripts/version.ps1` writes and verifies it:

```powershell
# Write the version into Cargo.toml (and sync Cargo.lock)
powershell -File scripts/version.ps1 apply 4.0.1

# Verify that Cargo.toml matches this tag; fail if it does not
powershell -File scripts/version.ps1 check 4.0.1

# Without a tag, only print the current version
powershell -File scripts/version.ps1 check

# Print the current version
powershell -File scripts/version.ps1 show
```

Semver is supported (for example `4.0.1` or `4.1.0-rc.1`, optionally with a leading `v`). A version containing `-` is treated as a **pre-release**. The installer requires a purely numeric four-part version, so it is converted automatically (`4.1.0-rc.1` → `4.1.0.0`).

## CI/CD workflows

The workflows live in `.github/workflows/`.

### `build-test.yml` — build and test

**Triggers**: PRs / pushes on any branch (except tags, and not when only `docs/` or the docs deployment workflow changed), and manual runs.

**What it does**: version consistency check → [i18n consistency check](/en/dev/contributing#i18n-consistency-check) → frontend install / test / build → `cargo fmt --check` → `cargo clippy` → `cargo test`. It does not make a production build or upload artifacts.

A new push to the same branch cancels the previous run automatically (`concurrency` + `cancel-in-progress`).

### `release.yml` — one-shot release

**Trigger**: manual (`workflow_dispatch`), with the version to release as input. **It must be triggered from `main`** (after the content to release has been merged into `main`): the `sign` environment that holds the signing credentials only allows `main`, and requires manual approval.

**What it does**:
1. Writes the version into `Cargo.toml` and syncs `Cargo.lock` with `version.ps1 apply`;
2. Exchanges its OIDC identity with [octo-sts](https://octo-sts.dev) for a short-lived `contents:write` token for this repository;
3. Commits the version change to the triggering branch through GraphQL `createCommitOnBranch`, and creates the annotated tag `v<version>`. Commits created through the API are signed by GitHub on the server side and carry the **Verified** badge;
4. Checks out that tag → verifies that the tag matches the version in the code → runs the frontend / Rust tests;
5. Assembles `dist/ZoneDeck` with `package.ps1 -SkipFrontend` → produces the uninstaller to be signed with `package.ps1 -PrepareUninstaller` → code-signs the two exes and the uninstaller → packs them into the installer with `package.ps1 -InstallerOnly -SignedUninstaller` → signs the installer itself separately → compresses `dist/ZoneDeck` into the portable zip;
6. Generates **build provenance** (a Sigstore attestation) → generates the release notes (an auto-generated changelog with a security notice at the end) → creates a **draft** Release and uploads the zip and the installer.

If the tag already exists, steps 2 and 3 are skipped and that tag is checked out and rebuilt. To rerun or republish, simply run the workflow again with the same version.

::: tip Why the uninstaller is signed separately
`unins000.exe` is embedded when the installer is compiled and only generated during installation, so signing `Setup.exe` afterwards does not reach it. Inno's external signing flow first compiles a `uninst-*.e64` (the first compilation stops there); once that is signed, it compiles again, and the signature travels with the installer into `unins000.exe`.
:::

::: info Where the credentials come from
The repository stores no long-lived credentials. The workflow uses its GitHub Actions OIDC identity to obtain a short-lived token from octo-sts. The conditions are declared in `.github/chainguard/tag-release.sts.yaml` (only runs on `main` / `dev` are allowed), and the token is revoked automatically when the job ends. The Octo STS App is on the branch protection bypass list, so committing the version needs no release PR.

The commit carries the Verified badge because it is created through the GitHub API and signed by GitHub on the server side; there is no server-side signing for tags, so the tag is a plain annotated tag.

Code signing goes through [super-simply-sign](https://github.com/IvanHanloth/super-simply-sign) with a Certum SimplySign certificate (cloud signing, no hardware token needed). The account email and the TOTP seed are stored in the `sign` environment (`CERTUM_EMAIL` / `CERTUM_OTP`), and only the release job can access them. Once the job declares an environment, the tail of the OIDC `sub` changes from `ref:refs/heads/...` to `environment:sign`, so the trust policy accepts both tails and the branch restriction is enforced by the `ref` claim instead.
:::

### `deploy-docs.yml` — docs site deployment

**Triggers**: pushes to `main` that touch the docs site (`docs/`, the related scripts and the dependency manifests), a Release being published / edited / deleted, and manual runs.

**What it does**: [i18n consistency check](/en/dev/contributing#i18n-consistency-check) → regenerate `docs/public/releases.json` (the data source older clients use to check for updates, containing only **non-draft** Releases) → VitePress build → check internal links and anchors → deploy to GitHub Pages.

::: warning The docs refresh only after you click "Publish" on the Release
`release.yml` creates a **draft** Release, and drafts do not raise the `published` event. You have to click **Publish release** on the web page to redeploy the docs site and write this version into `releases.json`.
:::

### `issue-title-check.yml` — issue title check

Automatically closes issues whose title is still the template's placeholder text.

### Releasing a new version

```
main ──① Release──▶ version commit (Verified) + v4.0.1 tag ──▶ build + draft Release
                                                                    │
                                                                    ② Publish
                                                                    ▼
                                                       docs site + releases.json refresh
```

1. Once the features are finished, merge `dev` into `main` through a PR as usual.
2. Run **"Release"** on `main` and enter the version (for example `4.0.1`). The `sign` environment requires manual approval, so the workflow starts only after you click **Review deployments** on the Actions page to let it through. It then places the version commit and the tag on `main`, completes the production build and leaves a **draft** Release.
3. Check the artifacts and the release notes, then click **Publish release** to publish it. This also refreshes the docs site and `releases.json`.
4. Merge `main` back into `dev` (or merge `main` before opening the next PR from `dev`) so that the version commit returns to `dev`.

To rerun or republish, run **"Release"** again with the same version.
