<p align="center"><img src="docs/alma-banner.png" alt="ALMA" width="720"></p>

# ALMA Hub

**ALMA Hub** is a desktop launcher for the ALMA family of AI models. It installs, verifies and runs each model on your
own computer: no account, no telemetry, no data leaves the machine.

**Author:** Alessandro Macaluso

<p align="center"><img src="docs/screenshots/hub_modules.png" alt="ALMA Hub" width="760"></p>

## Available modules

| Module | What it does | Code | Weights |
|---|---|---|---|
| **ALMA-EEG** | Assisted review of routine scalp EEG (EDF, images, PDF, phone photos). Research use only, not a medical device. | [ALMA-EEG](https://github.com/Slenderman0039/ALMA-EEG) | [Hugging Face](https://huggingface.co/alemc/ALMA-EEG) |

New modules and updates appear in ALMA Hub automatically when they are added to the signed catalog.

## Install

1. Download `ALMA-Hub_1.0.0_x64-setup.exe` from the [Releases](../../releases) page (Windows 10/11, 64-bit) and check
   its SHA-256 against the `.sha256` file published with it.
2. Run it. The installer is not code-signed yet, so Windows SmartScreen may warn: choose *More info → Run anyway*.
3. Open ALMA Hub, follow the three first-run steps (language, hardware check, module) and pick the install folder.

## How it works

- **Signed catalog.** ALMA Hub downloads `catalog.json` from [huggingface.co/alemc/ALMA-catalog](https://huggingface.co/alemc/ALMA-catalog)
  and accepts it only if its ed25519 signature matches the public key embedded in the launcher
  (`hub/src-tauri/keys/alma-catalog.pub`). The private key never leaves the author's machine.
- **Verified downloads.** The catalog pins the sha256 of every module manifest, and each manifest pins the sha256 and
  size of every file. Downloads resume after interruptions; a file with the wrong fingerprint is discarded.
- **Allow-listed hosts only.** Files are fetched over HTTPS from Hugging Face and GitHub; paths are checked against
  traversal; module archives are extracted safely (zip-slip protection).
- **Isolated environments.** Each module gets its own Python environment, created by [uv](https://github.com/astral-sh/uv)
  from the module's lock file.
- **Updates, uninstall, offline start.** Updates are detected by version and by content fingerprint; modules can be
  uninstalled; an installed module starts without network access. Opening a module closes the launcher.

## Repository layout

| Path | Content |
|---|---|
| `hub/` | ALMA Hub source (Tauri 2: Rust + TypeScript) |
| `catalog/` | tools to build and sign the module catalog, and a local mirror for tests |

### Build from source

Requirements: Rust (stable), Node.js 20.19+ and the [uv](https://github.com/astral-sh/uv) binary at `hub/src-tauri/bin/uv.exe`.

```
cd hub
npm ci
npm run tauri build
```

Tests: `cargo test --lib` in `hub/src-tauri`.

## License

Apache License 2.0 (see `LICENSE`). Third-party components are listed in `NOTICE.md`. Each module has its own license,
credits and terms, shown in its repository and inside its app.
