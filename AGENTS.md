# Webizen Dual-Stack Browser (`webizen-browser`) — Agent Guide

## Intellectual Property & Vocabulary
- **Copyright (c) 2026 Timothy Charles Holborn** — License: **CC BY-NC-ND 4.0** (Permissive Commons commercial-paydown pathway).
- Never use `"sovereign"` or `"self-sovereign"`; use human-rights vocabulary (**human rights**, **human dignity**, **human agency**, **natural person**, **moral rights**, **sanctuary / selfhood**, **Permissive Commons**).
- Zero MPL-2.0 contamination: never read or depend on `C:\github\archive-servo-chora`.

## Local-First Sibling Dependencies
- All first-party sibling dependencies (`etalon`, `chora`, `qualiaDB`, `Aether`, `qap-compiler`, `hypermedia-production`) MUST point to local filesystem working trees (`C:/github/...`) via `[workspace.dependencies]` and `[patch]` tables so unpushed local improvements are honored directly.
- Never reset, revert, or modify uncommitted work in sibling repositories without explicit authorization.

## Dual-Stack Isolation Invariants
1. `http://` and `https://` tabs execute strictly in `viewport-chora-2d` (sandboxed V8 + `web-security-policy`) with zero direct access to QualiaDB `.q42` vaults, VibeScript host capabilities, or personalisation/social-web state.
2. `qualia://`, `webizen://`, `sanctuary://`, `solid://`, `.10d`, `.hmc`, `.q42`, `.qap`, and `.vibe` targets route exclusively to native Qualia/Webizen viewports or Solid vaults and never downgrade to legacy compatibility tabs.
3. Personalisation and Social-Web capabilities are hosted behind `browser-ext-abi` and `SanctuaryQuarantineManager` (`collect != activate`) so they can be updated over time via signed `.qap` + `.vibe` modules without rebuilding the core browser binary.
