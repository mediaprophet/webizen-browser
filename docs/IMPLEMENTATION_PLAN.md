# Webizen Dual-Stack Native Browser — Comprehensive Implementation Plan (Cloud-Agent Handoff)

**Copyright (c) 2026 Timothy Charles Holborn**  
**License:** `CC-BY-NC-ND-4.0` (Zero MPL-2.0, zero WebView/Chromium/Electron, zero Ollama)  
**Repository:** `C:\github\webizen-browser` (`https://github.com/mediaprophet/webizen-browser.git`, branch `dual-stack-native-v1`)

---

## 1. Mission & Architectural Invariants

Build a production-grade, daily-usable **Webizen Dual-Stack Native Browser** uniting:
1. **Full Clean-Room Web Engine (`C:\github\chora`, 38 crates):** A complete clean-room Rust replacement for Servo/Chromium (`net-http3`, `dom-core`, `css-syntax/selectors/cascade`, `layout-fc/floats-tables/pagination`, `text-parley`, `render-vello-etalon`, `js-v8-host`, `dom-v8-bindings`, `wasm-host`, `forms-ime`, `media-demux`, `media-utility`, `webaudio`, `rtc-bridge`, `webnn-etalon`, `pdf-vello`, `storage-redb`, `qualia-web-bridge`, `browser-shell`).
2. **Native QualiaDB / Webizen 3D & VibeScript Stack (`C:\github\qualiaDB`, `C:\github\etalon`, `C:\github\Aether`, `C:\github\synth`):** Native Etalon GPU rendering of `.10d` (`HOLO 0x0306`), `.hmc`, `.q42`, `.vibe`, `webizen.native-world/v1` streaming worlds, Place Discovery & Multi-Repo Asset Authoring, Synth + native Etalon `.p64` / Qualia LLM / opt-in Online LLM studio, and Scenario/Storytelling studio.
3. **Extensible Personalisation & Social-Web:** Hosted behind the versioned `.qap` / VibeScript extension ABI (`crates/browser-ext-abi`, `collect != activate` quarantine) so Personalisation and Social-Web (`did:qi` Who-Plane, WebID Handle-Plane, Solid LDP pods, QDNF peer channels) can be updated independently over time.

### Strict Rules for All Cloud & Local Agents
- **License & Vocabulary:** Strictly `CC-BY-NC-ND-4.0`. Never use `"sovereign"` or `"self-sovereign"` — use human-rights vocabulary (`human rights`, `human dignity`, `human agency`, `natural person`, `moral rights`, `sanctuary / selfhood`, `Permissive Commons`).
- **No Third-Party Shortcuts:** Do NOT introduce WebView2/Wry/Chromium/Electron, MPL-2.0 Servo crates, or Ollama. Local LLM inference uses **Etalon `.p64`** (`etalon-inference`) and/or the **QualiaDB / Synth local daemon** (`127.0.0.1:4242`), with Online API strictly opt-in and disabled by default.
- **Strict Honesty / Definition of Done:** Never claim a work package is complete based on `cargo check` or unit tests alone. Every UI/rendering feature must be verified with real rendered output, real input events, and explicit disclosure of any remaining gaps.
- **Process Isolation:** Keep `workers/chora-2d-worker` (to be evolved into the full Chora web engine worker) as an isolated out-of-process sub-workspace (`exclude`d from root `Cargo.toml`) so untrusted web tabs never share memory with the trusted QualiaDB/Sanctuary host AND to avoid Cargo lockfile collisions with `Aether/vendor/chora`.

---

## 2. Current Workspace Map & Honest Baseline Status (`v8`)

| Crate / Path | Role | Verified Working in `v8` | Known Gaps to Fix |
|---|---|---|---|
| `crates/browser-core` | Dual-stack URL router, tab manager, history | Multi-tab state, history, scheme routing (4 tests pass) | Hardcodes `webizen.au` by hostname instead of declarative HTML `<canvas id="native-world">` detection |
| `crates/browser-ext-abi` | `.qap` extension ABI v1, quarantine, upgrade/rollback | Stage/activate/rollback flow (1 test pass) | Needs real QECP (`Ed25519 + ML-DSA-87`) signature verification via `qap-format-core` |
| `crates/viewport-chora-2d` + `workers/chora-2d-worker` | Isolated clean-room Chora web engine worker + Etalon/Scene blit | Live HTTPS fetch, external `<link rel="stylesheet">` CSS, `example.org` & `w3.org` rendering, 23 clickable link hit-boxes | Missing `<script type="module">`, `wasm-host`, `<canvas>` WebGPU/Etalon bindings (so `webizen.au` WASM cannot run yet), `<img>` decoding, `forms-ime`, and `text-parley` word spacing fix |
| `crates/viewport-webizen-3d` | Native Etalon GPU 3D viewport + `.10d` decoder + `webizen.native-world/v1` streamer | Real Cotter Bend GIS `.10d` terrain/river/road/structures streaming from `webizen.au` + local Qualia cache, orbit/zoom/pick, XYZ gizmo (3 tests pass) | Uses flat vertex tints instead of `.10d` PBR textures/materials; no WASD fly/walk camera; no sky/water shader; doesn't execute `.vibe` realms or `.q42` world graphs yet |
| `crates/place-studio` | Place discovery, multi-repo asset scanner, `AREF`/`INST`/`IOVR` manifold save & publish queue | Scans `eco-intent`, `poiesis`, `anatomy`, `ecopunk`, `synth/production`; saves `.q42` + `.vibe` + `.n3` locally (1 test pass) | Needs live 3D gizmo drag transforms and real Synth publish execution |
| `crates/synth-llm-bridge` | Synth CLI + Local/Online LLM bridge | Synth CLI `find`, `.vibe` drafting, Qualia LLM & Online API HTTP client, Ollama removed (1 test pass) | `LocalEtalonP64` is currently a stub; needs real `etalon-inference` `.p64` execution + live `synth_produce_present` asset generation |
| `crates/scenario-studio` | Dialogue trees, `LogicExpr`, triggers, simulator, `.vibe`/`.n3` compiler | Validation, simulation, `.vibe`/`.n3` export, 3D entity trigger binding (1 test pass) | Needs full visual CRUD for actors/conditions/triggers and in-viewport 3D dialogue playback overlay |
| `crates/browser-chrome-aether` | Frameless Aether RSX browser UI | Frameless drag (`(+110,+55)` verified), minimize/maximize/close, resize reflow, Daylight/Obsidian themes, spinning 3D emblem, working buttons & `<input>` | Drawers do not scroll (`overflow-y`); manual pixel-width math instead of fluid flex; missing `Ctrl+C`/`Ctrl+V`/`Ctrl+A` in `<input>`, vector icons, tab overflow (>4 tabs) |
| `crates/personalisation-host` & `crates/social-web-host` | Starter `.qap` hosts | Local bookmarks, themes, starter annotations (2 tests pass) | Phase 2: wire live `qualia-solid-bridge` (Solid LDP) and `qualia-peer` (QDNF) |
| Upstream `C:\github\Aether` | Native shell & paint bridge (`clean_room_doc.rs`, `native_shell.rs`, `paint_bridge.rs`) | Fixed `doc.poll(None)` on input/resize, real key mapping, `border-radius` rounded rects, live `<input>` text & caret | Needs scroll container support (`overflow-y: auto`), clipboard `Ctrl+C`/`Ctrl+V`, and `flex: 1` sizing fix in `layout-fc` |

---

## 3. Cloud-Agent Execution Plan (Prioritized Work Packages)

### WP-1 — Full Clean-Room Chora Web Engine Parity (WASM, ES Modules, `<canvas>`, `<img>`, Kerning, Forms)
**Goal:** Make the Chora web worker a genuine full web engine capable of running `https://webizen.au`'s WASM bundle as well as modern websites.
- **Targets:** `workers/chora-2d-worker/` (rename/alias to `chora-web-worker`), `crates/viewport-chora-2d/`, and upstream `C:\github\chora\crates\{js-v8-host, dom-v8-bindings, wasm-host, text-parley, render-vello-etalon, forms-ime}`.
- **Tasks:**
  1. **Fix `text-parley` word spacing:** Diagnose why spaces between words collapsed in `example.org` (`Thisdomainisforusein...`) inside `ParleyShaper::shape_run` / `layout-floats-tables` and fix glyph advance preservation for ASCII spaces.
  2. **Wire ES Modules (`<script type="module">`):** Fetch module graphs recursively via `net-http3` (resolving relative/bare imports), compile & evaluate via V8 `Module::compile` + `instantiate_module` in `js-v8-host`.
  3. **Wire `wasm-host` into `js-v8-host` / `dom-v8-bindings`:** Expose `WebAssembly.compile`, `WebAssembly.instantiate`, and `WebAssembly.instantiateStreaming` backed by `chora/crates/wasm-host` + `net-http3` fetch.
  4. **Wire `<canvas>` 2D & WebGPU (Etalon) bindings:** Expose `HTMLCanvasElement.getContext("2d" | "webgpu" | "webgl2")` backed by Etalon GPU so WASM apps like `webizen.au` can render into `<canvas>` when running in Web/WASM mode.
  5. **Wire `<img>` decoding:** Fetch `<img src="...">` via `net-http3`, decode PNG/JPEG/WebP/SVG, and emit `DisplayItem::Image` into `render-vello-etalon`.
  6. **Wire `forms-ime`:** Support focus, typing, and submission for `<input>`, `<textarea>`, and `<form>` inside web tabs.
- **Acceptance Gate:**
  - Opening `https://webizen.au` in Web/WASM mode executes its `<script type="module">` + WASM loader without JS exceptions and renders live frames.
  - `https://example.org` renders with crisp, properly spaced words and clickable `Learn more` link.
  - `https://www.w3.org` renders external CSS, decoded images, and interactive links.

---

### WP-2 — Declarative Native Webizen Detection & `webizen-website` Handshake
**Goal:** Any Webizen site (not just hardcoded `webizen.au`) is detected from its HTML/manifest contract, and `webizen-website` itself can detect that it is running inside a native QualiaDB/Etalon browser.
- **Targets:** `crates/browser-core/src/router.rs`, `crates/viewport-chora-2d/`, `crates/viewport-webizen-3d/`, `crates/browser-chrome-aether/src/lib.rs`, and `C:\github\webizen-website\site\`.
- **Tasks:**
  1. **Native Capability Handshake:** Send `Accept: application/vnd.qualia.world+q42, text/html;q=0.9` and `X-Webizen-Native-Host: etalon-qualia/1` on HTTP requests; expose `window.__WEBIZEN_NATIVE__ = { engine: "etalon-qualia", version: "0.1", supports10d: true, supportsQ42: true, supportsVibe: true }` in Chora web tabs so `webizen-website` scripts can detect native rendering support cleanly.
  2. **Declarative World Discovery:** Inspect fetched HTML for `<canvas id="native-world" data-boot-vibe="..." data-boot-q42="..." data-scene="..." data-construct-graph="..." data-hmc-zone="..." data-place-uri="...">` (see `C:\github\webizen-website\site\index.html#L74`).
  3. **Seamless Native <-> Web/WASM Toggle:** Add a 1-click engine switcher pill in the omnibox (`Native 3D` <-> `Web / WASM`) so users can always switch any Webizen site between native Etalon/QualiaDB rendering and standard Chora WASM execution.
- **Acceptance Gate:** Navigating via the omnibox to `webizen.au` (or a local `http://127.0.0.1` copy of `webizen-website`) detects `<canvas id="native-world">` automatically without hostname hardcoding, streams its declared assets natively, and cleanly toggles to WASM mode on demand.

---

### WP-3 — Production PBR 3D World Renderer, `.vibe` Realms & Camera Navigation
**Goal:** Elevate `viewport-webizen-3d` from flat-tinted meshes to a rich, navigable Living World renderer.
- **Targets:** `crates/viewport-webizen-3d/src/{lib.rs, mesh_10d.rs, world_streamer.rs}`.
- **Tasks:**
  1. **Decode `.10d` Materials & UVs:** Parse `SectionType::Materials (13)`, `SectionType::TextureCoordinates (14)`, and `SectionType::FieldSidecar (8)` (`HOLO 0x0306` + per-vertex normals) in `mesh_10d.rs`.
  2. **PBR + Sky + Water Shaders:** Upgrade `MESH_3D_WGSL` to physically based metallic-roughness + hemisphere IBL + atmospheric sky dome + animated reflective water shader for `cotter-river`.
  3. **Navigation & Grounding:** Add `WASD` + `Q/E` + mouse-look fly/walk camera controls, terrain height clamping against `cotter-terrain`, and double-click-to-teleport to any `webizen.au` realm (`field-studio`, `community-grounds`, `earth-solar-orbit`).
  4. **Interactive 3D Gizmo Dragging:** Allow dragging the Red/Green/Blue XYZ gizmo axes in the 3D viewport to move/scale placed Place Studio assets in real time.
  5. **Real `.vibe` & `.q42` World Evaluation:** Load and evaluate the site's declared `data-boot-vibe` (`/realms/public-construct.vibe`, `/world/time-of-day.vibe`) via `vibe` crate and query `data-boot-q42` (`/data/ewm/realms/*.q42`).
- **Acceptance Gate:** `https://webizen.au` renders Cotter Bend with PBR materials, sky, animated river water, foliage, and buildings at >= 60fps; WASD navigation and gizmo drag-to-move work interactively.

---

### WP-4 — Native Etalon `.p64` Local LLM & Live Synth Production Pipeline
**Goal:** Replace the offline stub in `LocalEtalonP64` with real native Etalon inference and wire end-to-end Synth asset production into the active Place.
- **Targets:** `crates/synth-llm-bridge/src/lib.rs`, `crates/browser-chrome-aether/src/lib.rs`.
- **Tasks:**
  1. **Native Etalon `.p64` Inference:** Wire `etalon-inference` + `etalon-model` (from `C:\github\etalon\crates\etalon-inference`) so selecting a local `.p64` weight vault runs real local token generation on GPU/CPU with zero network egress.
  2. **QualiaDB / Synth Daemon Live Chat:** Support streaming responses from `http://127.0.0.1:4242/v1/chat/completions` and opt-in Online APIs.
  3. **Live Synth Asset Compilation:** Invoke `synth-mcp` (`synth_produce_present` / CLI) to compile drafted `.vibe` scripts into real `.10d` / `.hmc` / `.q42` artifacts inside `saved-places/<place-slug>/assets/` and hot-load the resulting `.10d` directly into `viewport-webizen-3d`.
- **Acceptance Gate:** Drafting and producing an asset via Synth & LLM Studio emits a real validated `.10d` container on disk and renders it immediately in the active 3D Place.

---

### WP-5 — Aether Native Chrome, Scrolling, Clipboard & Visual Polish
**Goal:** Make the browser UI feel like a genuine, polished desktop browser at any window size.
- **Targets:** `C:\github\Aether\packages\native\src\{native_shell.rs, paint_bridge.rs}`, `crates/browser-chrome-aether/src/lib.rs`.
- **Tasks:**
  1. **Scrollable Containers (`overflow-y: auto`):** Support mouse-wheel scrolling and clip rects in `paint_bridge.rs` + `native_shell.rs` so Place Studio, Synth & LLM, and Scenario Studio drawers scroll smoothly.
  2. **Clipboard & Text Editing in `<input>`:** Implement `Ctrl+C`, `Ctrl+V`, `Ctrl+X`, `Ctrl+A`, cursor selection, and `Home`/`End` in Aether's native `<input>` handler.
  3. **Fluid Responsive Layout & Tab Overflow:** Fix `flex: 1` width propagation in `layout-fc` / `browser-chrome-aether`, remove hardcoded width arithmetic, add double-click titlebar to maximize/restore, and support >4 tabs cleanly.
  4. **Visual & Icon Polish:** Replace ASCII button labels (`<`, `>`, `R`, `_`, `+`, `x`, `//`) with crisp vector/SVG or 3D icons, refine typography, hover/focus rings, and add omnibox URL history autocomplete.
- **Acceptance Gate:** Resizing from `960x620` to `2560x1440` produces zero clipped/overlapping elements; drawers scroll smoothly; `Ctrl+V` pastes URLs into the omnibox and `Enter` navigates immediately.

---

### WP-6 — Full Scenario & Storytelling Visual Editor + In-Viewport Playback
**Goal:** Complete the interactive Scenario Design Studio for Places.
- **Targets:** `crates/scenario-studio/`, `crates/browser-chrome-aether/src/lib.rs`.
- **Tasks:**
  1. Full visual CRUD for **Actors** (bound to 3D entity URIs), **Dialogue Nodes**, **Conditional Choices** (`LogicExpr` builder), **State Effects**, and **Environment Triggers** (`OnPick3dEntity`, `OnProximity`, `OnEnterPlace`).
  2. **Live In-Viewport Play Mode:** Clicking a 3D entity bound to a trigger opens a sleek translucent dialogue overlay at the bottom of the 3D viewport where choices mutate live world state.
  3. Export & round-trip persistence with the active Place (`scenario.vibe`, `scenario.n3`, `scenario.json`).
- **Acceptance Gate:** Authoring a 3-branch scenario, binding a trigger to a placed `.10d` asset, clicking the asset in 3D, and playing through all branches works end-to-end.

---

### WP-7 — Phase 2: Live Social-Web & Signed `.qap` Extension Lifecycle
**Goal:** Upgrade Personalisation and Social-Web from starter hosts to live federated QualiaDB / Solid / QDNF modules.
- **Targets:** `crates/social-web-host/`, `crates/personalisation-host/`, `crates/browser-ext-abi/`.
- **Tasks:**
  1. Wire `qualia-solid-bridge` (Solid LDP pod read/write + WAC access control) and `qualia-peer` (QDNF peer messaging/sync) into `social-web-host`.
  2. Keep Who-Plane (`did:qi`) strictly separated from Handle-Plane (`WebID` / Solid profile).
  3. Wire real QECP (`Ed25519 + ML-DSA-87`) `.qap` signature verification, staging quarantine (`collect != activate`), live hot-upgrade, and rollback via `qap-format-core`.
- **Acceptance Gate:** Live Solid pod annotation/bookmark sync and signed `.qap` upgrade/rollback integration tests pass.

---

## 4. Cloud-Agent Environment & Build Notes

- **Sibling Dependencies (`Cargo.toml`):** Currently pinned to local paths (`C:/github/Aether`, `C:/github/etalon`, `C:/github/qualiaDB`, `C:/github/qap-compiler`, `C:/github/hypermedia-production`, `C:/github/chora`) so unpushed local improvements are honored.
  - When running in a cloud container without `C:/github/*`, clone the corresponding sibling repos from `https://github.com/mediaprophet/{Aether,etalon,qualiaDB,qap-compiler,hypermedia-production}` and `https://github.com/WebCivics/chora` into a common parent directory and update the relative paths (or `[patch]` entries) in `Cargo.toml` and `workers/chora-2d-worker/Cargo.toml`.
- **Required Upstream `Aether` Commit:** Ensure `mediaprophet/Aether` includes the `packages/native-dom/src/clean_room_doc.rs`, `packages/native/src/native_shell.rs`, and `packages/native/src/paint_bridge.rs` fixes pushed alongside this branch.
- **Verification Commands:**
  ```powershell
  cargo test --workspace
  cargo build --release -p webizen-browser-app
  cd workers/chora-2d-worker && cargo build --release
  ```
