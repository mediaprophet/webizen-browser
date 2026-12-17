# Webizen Browser (`0.1.0-dev`)

<p align="center">
  <img src="packaging/icons/webizen-browser.svg" width="96" height="96" alt="Webizen Browser Emblem" />
</p>

**Webizen Browser** is a dual-stack native desktop browser uniting:

1. **Human-Centric 3D Web & Worlds** — native **QualiaDB**, **VibeScript**, **Holographic 10D v2 (`.10d`) PBR**, **Etalon GPU**, and **QECP (`Ed25519 + ML-DSA-87`) signed `.qap`** extensions.
2. **Traditional 2D Web** — process-isolated, clean-room **Chora 2D** web worker (`chora-2d-worker`) with ES modules, WebAssembly streaming (`WebAssembly.compileStreaming` / `instantiateStreaming`), Canvas2D / WebGPU (Etalon), image decoding, and `forms-ime` — with **zero Chromium, zero Electron, zero WebView2/Wry, zero MPL-2.0, and zero Ollama**.

---

## Key Capabilities (`v0.1.0-dev`)

- **Dual-Stack Declarative Routing:** Automatically detects `<canvas id="native-world" data-boot-vibe=... data-boot-q42=... data-hmc-zone=...>` on any origin, exposes `window.__WEBIZEN_NATIVE__` + `X-Webizen-Native-Host: etalon-qualia/1`, and provides a 1-click **`3D ⇄ Web`** toggle in the omnibox.
- **Native PBR 3D World Viewport (`viewport-webizen-3d`):** `.10d` PBR materials & UVs, Cook-Torrance GGX + hemisphere IBL + sky dome + animated water WGSL shader, `WASD`/`Q`/`E` terrain-grounded navigation, 1-click **Realm Teleport** (`Field`, `Grounds`, `Orbit`), interactive **XYZ Gizmo** manipulation, and live VibeScript (`vibe::eval_cell`) realm execution.
- **Clean-Room 2D Web Worker (`chora-2d-worker`):** OS-process-isolated 2D web renderer with Parley word-spacing text layout, URL-backed ES modules, `WebAssembly` streaming, Canvas2D framebuffer blitting, PNG/JPEG/WebP/GIF `<img>` decoding, and interactive form controls.
- **Native Aether Desktop Chrome (`browser-chrome-aether`):** Obsidian (dark) & Daylight (light) themes, frameless titlebar with double-click maximize/restore, adaptive `>4` tab overflow, unified omnibox with `★` bookmarking & URL history autocomplete, scrollable `overflow-y: auto` studio drawers, and full `<input>` clipboard/selection editing (`Ctrl+A/C/V/X`, `Home`/`End`).
- **Built-In Creator Studios:**
  - **Place Studio:** Compose `.10d` assets from sibling ecosystem repos, nudge/remove instances, save locally (`.q42` + `.vibe` + `.n3`), and queue publish jobs.
  - **Synth & Local LLM Bridge:** Native local **Etalon `.p64`** vault verification (`PreparedP64::parse`, fail-closed) + QualiaDB local daemon (`127.0.0.1:4242`) + strictly opt-in online API, with 1-click **`Produce & Hot-Load .10d`**.
  - **Scenario Studio:** Visual CRUD for Actors, Dialogue Nodes, Conditional Choices (`LogicExpr`), State Effects, and 3D `OnPick3dEntity` triggers, plus a translucent **In-Viewport 3D Dialogue Overlay** and Place round-trip persistence (`scenario.json`, `scenario.vibe`, `scenario.n3`).
  - **Personalisation & Social-Web (`.qap`):** Live **QECP (`Ed25519 + ML-DSA-87`)** `.qap` quarantine (`collect != activate`), hot-upgrade, and deterministic rollback; live **Solid LDP + WAC** pod annotation sync (`qualia-solid-bridge`) and **QDNF** protected peer presence (`qualia-peer`) with strict **Who-Plane (`did:qi`) vs Handle-Plane (`WebID`)** isolation.

---

## Desktop Installers (Linux, macOS, Windows)

Prebuilt release packages are published under **[GitHub Releases](https://github.com/mediaprophet/webizen-browser/releases)** (starting with `v0.1.0-dev`):

| Platform | Installer / Package | Notes |
| --- | --- | --- |
| **Linux (`x86_64`)** | `webizen-browser_0.1.0-dev_linux_amd64.deb` | Installs `/usr/lib/webizen-browser/{webizen-browser,chora-2d-worker}`, `/usr/bin/webizen-browser`, `.desktop` entry, SVG icon, and `qualia://` URI handler (`sudo apt install ./webizen-browser_*.deb`). |
| **Linux (`x86_64` Portable)** | `webizen-browser-0.1.0-dev-linux-amd64.tar.gz` | Extract and run `./install-user.sh` for a user-local `~/.local` install. |
| **macOS (`arm64` & `x86_64`)** | `Webizen-Browser-0.1.0-dev-macos-<arch>.dmg` | Drag `Webizen Browser.app` into `Applications` (bundles both `webizen-browser` and `chora-2d-worker`). |
| **Windows (`x64`)** | `Webizen-Browser-0.1.0-dev-windows-x64-setup.exe` | Native NSIS installer with Start Menu & Desktop shortcuts, `qualia://` URI protocol registration, and uninstaller. |
| **Windows (`x64` Portable)** | `Webizen-Browser-0.1.0-dev-windows-x64-portable.zip` | Unzip anywhere and launch `webizen-browser.exe`. |

---

## Building from Source

### 1. Clone Sibling Ecosystem Repositories
Place all sibling repositories in a common parent directory (e.g. `~/github/` or `C:\github\`):

```bash
git clone -b dual-stack-native-v1 https://github.com/mediaprophet/webizen-browser.git
git clone -b wp5-aether-chrome-polish https://github.com/mediaprophet/Aether.git
git clone -b wp1-chora-engine-parity https://github.com/mediaprophet/chora.git
git clone -b 0.0.41.6 https://github.com/mediaprophet/etalon.git
git clone -b 0.0.41.6 https://github.com/mediaprophet/qualiaDB.git
git clone -b main https://github.com/mediaprophet/qap-compiler.git
git clone -b 0.0.41.6 https://github.com/mediaprophet/hypermedia-production.git
git clone -b 0.0.41.6 https://github.com/mediaprophet/webizen-website.git
```

### 2. Test & Run

```bash
cd webizen-browser
cargo test --workspace
cargo test --manifest-path workers/chora-2d-worker/Cargo.toml
cargo run --release -p webizen-browser-app
```

### 3. Build Native Installers Locally

- **Linux (`.deb` + `.tar.gz`):**
  ```bash
  ./packaging/linux/build-linux-packages.sh 0.1.0-dev amd64
  ```
- **macOS (`.dmg` + `.zip`):**
  ```bash
  ./packaging/macos/build-macos-dmg.sh 0.1.0-dev arm64
  ```
- **Windows (NSIS `setup.exe` + portable `.zip`):**
  ```powershell
  .\packaging\windows\build-windows-installer.ps1 -Version 0.1.0-dev
  ```

---

## Workspace Architecture

| Crate / Worker | Role |
| --- | --- |
| `crates/webizen-browser-app` | Desktop executable (`webizen-browser`) |
| `crates/browser-chrome-aether` | Native Aether RSX browser chrome & creator studios |
| `crates/browser-core` | Dual-stack URI router, declarative `<canvas id="native-world">` detector, tab manager |
| `crates/viewport-webizen-3d` | Etalon GPU PBR 3D world renderer, `.10d` loader, sky/water shaders, WASD & gizmo |
| `crates/viewport-chora-2d` | Host bridge to isolated `chora-2d-worker` process |
| `workers/chora-2d-worker` | Standalone clean-room 2D web worker (excluded from root workspace for process isolation) |
| `crates/place-studio` | Multi-repo `.10d` asset discovery, Place manifold composition & publishing |
| `crates/synth-llm-bridge` | Etalon `.p64` local LLM verification & Holographic 10D v2 asset compilation |
| `crates/scenario-studio` | Interactive scenario graph, `LogicExpr` simulator, `.vibe`/`.n3` compiler |
| `crates/personalisation-host` | Dual-stack `.q42` bookmarks, lenses & personalisation `.qap` host |
| `crates/social-web-host` | Solid LDP + WAC pod sync (`qualia-solid-bridge`) & QDNF peer presence (`qualia-peer`) |
| `crates/browser-ext-abi` | QECP (`Ed25519 + ML-DSA-87`) `.qap` verification, quarantine, hot-upgrade & rollback |

---

## Intellectual Property & License

**Copyright (c) 2026 Timothy Charles Holborn**  
**License:** Attribution-NonCommercial-NoDerivatives 4.0 International (**CC BY-NC-ND 4.0**). See [`LICENSE`](LICENSE) for full terms.
