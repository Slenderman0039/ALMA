<p align="center"><img src="docs/alma-banner.png" alt="ALMA" width="720"></p>

# ALMA Hub

**ALMA Hub** is a desktop launcher for the ALMA family of AI models. It installs, verifies and runs each model on your
own computer: no account, no telemetry, no data leaves the machine.

**Author:** Alessandro Macaluso

<p align="center"><img src="docs/screenshots/hub_modules.png" alt="ALMA Hub" width="760"></p>

## Available modules

| Module | What it does | Documentation | Model |
|---|---|---|---|
| **ALMA-EEG** | Experimental analysis of routine scalp EEG (EDF, images, PDF, phone photos). Research use only, not a medical device, not for clinical use. | [ALMA-EEG](https://github.com/Slenderman0039/ALMA-EEG) | [Hugging Face](https://huggingface.co/alessandromacaluso/ALMA-EEG) |

New modules and updates appear in ALMA Hub automatically when they are added to the signed catalog.

## Requirements

| | |
|---|---|
| Operating system | Windows 10/11, 64-bit, or macOS 14 or later on Apple silicon (tested on macOS 26.6 with an M1) |
| Launcher | about 13 MB (Windows) or 20 MB (Mac); internet access is needed to install or update a module |

Each module has its own requirements, shown before you install it. For ALMA-EEG: 16 GB of memory, 18 GB of free disk space,
about 10.5 GB of model files to download plus the Python packages and, recommended, an NVIDIA graphics card with 6 GB of memory or more. Without one it runs on the
processor, more slowly.

## Install

### Windows

1. Download `ALMA-Hub_1.0.2_x64-setup.exe` from the [Releases](../../releases) page (Windows 10/11, 64-bit) and check
   its SHA-256 against the `.sha256` file published with it.
2. Run it. The installer is not code-signed yet, so Windows may show "Windows protected your PC" with an unknown publisher. If the
   SHA-256 matches, choose *More info → Run anyway*.
3. Open ALMA Hub, follow the three first-run steps (language, hardware check, module) and pick the install folder.

### Mac (Apple silicon)

1. Download `ALMA-Hub_1.0.2_arm64.dmg` from the [Releases](../../releases) page.
2. Open it and drag **ALMA Hub** to *Applications*. The app is signed with an Apple Developer ID and notarized by Apple.
3. Open ALMA Hub and follow the same first-run steps. On a Mac, ALMA-EEG uses the graphics processor of the Apple chip; close other heavy applications if the computer has 16 GB of memory.

## How it works

- **Signed catalog.** ALMA Hub downloads `catalog.json` from [huggingface.co/alessandromacaluso/ALMA-catalog](https://huggingface.co/alessandromacaluso/ALMA-catalog)
  and accepts it only if its ed25519 signature matches the public key embedded in the launcher. The private key never leaves the author's machine.
- **Verified downloads.** The catalog pins the sha256 of every module manifest, and each manifest pins the sha256 and
  size of every file. Downloads resume after interruptions; a file with the wrong fingerprint is discarded.
- **Allow-listed hosts only.** Files are fetched over HTTPS from Hugging Face and GitHub; paths are checked against
  traversal; module archives are extracted safely (zip-slip protection).
- **Isolated environments.** Each module gets its own Python environment, created by [uv](https://github.com/astral-sh/uv)
  from the module's lock file. The Python packages come from PyPI and from the PyTorch package index.
- **Updates, uninstall, offline start.** Updates are detected by version and by content fingerprint; modules can be
  uninstalled; an installed module starts without network access. Opening a module closes the launcher.

## License

The ALMA Hub program is distributed under the Apache License 2.0 (see `LICENSE`). This repository provides the installer and the
documentation, not the source code of the launcher. Third-party components are listed in `NOTICE.md` and
`THIRD_PARTY_LICENSES.txt`. Each module has its own license,
credits and terms, shown in its repository and inside its app.
