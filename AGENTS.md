# AGENTS.md — SigmaOS-dpkg-trigger

## Build & Test

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

## Rules

- No unsafe code (`#![forbid(unsafe_code)]`).
- No hardcoded secrets — env vars or secret manager only.
- GPL-3.0-or-later. SigmaOS identity only; no upstream project references.
- Single `main` branch; feature branches only for work needing tests.
- Tests follow AAA pattern.
- Component manifest: `COMPONENT.toml`. Interconnect: `tools-sigmaos.sh`.
- NO DEMO & NO STUB — real working code only.

## Component notes

- `dpkg-trigger`-compatible explicit trigger activation: appends
  `name pkg|-` lines to `triggers/Unincorp` (prepend-dedup merge),
  --await/--no-await (last wins, default await), --by-package or
  DPKG_MAINTSCRIPT_PACKAGE, --no-act, --check-supported, --admindir/
  --root (parse-order admin-dir reset), trigger-name + package-name
  validation matching real error text.
- Differential-verified against real dpkg-trigger 1.22.x. Known
  divergences: multi-entry order is insertion order (real uses internal
  hash order); --no-act validates without writing (real segfaults);
  DPKG_MAINTSCRIPT_PACKAGE accepted as awaiter fallback.

## Repository Skill

- Read `.agents/skills/sigmaos-dpkg-trigger-maintenance/SKILL.md` before changing code, tests, manifests, or documentation.
- Also load `~/.agents/skills/sigmaos-universal-component-maintenance/SKILL.md` (universal rules for all SigmaOS repos).
- Also load `~/.agents/skills/sigmaos-engineering-principles-extended/SKILL.md` (domain-specific rules).
- Also load `.agents/skills/sigmaos-debian-mint-parity/SKILL.md`, `.agents/skills/sigmaos-testing-and-verification/SKILL.md`, and `.agents/skills/sigmaos-docs-wiki-and-security/SKILL.md`.
