# ADR-0002 — Pragmatic test-driven development

Date: 2026-12-02
Status: Accepted — development method, not production release approval.
Scope: ZapFast Legacy, a personal-use native WhatsApp client for iPad 2 / iOS 9.3.5.

## Context and problem

The project has one intended user, limited hardware and an already qualified native foundation (P0.12). The main risks are legacy-platform regressions, protocol changes, data loss, credential exposure and excessive resource use. A large product-development process or dedicated test infrastructure would cost more than it contributes. The objective is a working, maintainable personal application, not a commercial platform.

## Alternatives and criteria

- Ad hoc implementation followed by manual testing: minimal initial effort, but poor regression detection and reproducibility on ARMv7.
- Comprehensive enterprise TDD/ATDD, coverage gates, dedicated test infrastructure and release processes: strong formal assurance but disproportionate maintenance for a single-user project.
- Pragmatic TDD with focused automated tests and physical acceptance: preferred balance of simplicity, correctness, reproducibility, security and development speed.

## Decision

Use test-first development where behavior can be automated; reuse upstream tests instead of duplicating them. Keep one small change at a time:

1. RED: specify expected observable behavior and add a focused failing test; verify failure is for the intended reason.
2. GREEN: implement the smallest correct change and pass the new and relevant existing tests.
3. REFACTOR: simplify or optimize only where useful; retain passing tests.
4. QUALIFY: verify the actual iPad when a change affects runtime, ABI, protocol, storage, media, UI or resource consumption. Batch low-risk changes into a physical candidate where sensible.

Exploratory spikes, UI layout and documentation need not manufacture a failing test. Record a reproducible acceptance check instead. Fix bugs with a regression test when practical; explain exceptions briefly. Do not write tests merely to increase coverage.

## Minimal test architecture

| Layer | Default approach |
|---|---|
| Pure logic, parsing, storage rules | Rust built-in tests; small deterministic synthetic fixtures |
| Protocol and adapters | Existing pinned upstream tests and focused integration tests |
| Legacy ARMv7 / iOS 9 compatibility | Existing GitHub Actions build and signed canary pipeline; preserve provenance and regression markers |
| Actual UI, lifecycle, resources | Small repeatable manual/physical checks on the iPad; automate only when it saves effort |
| Live service | Explicitly authorized, bounded, isolated checks; never automatic in CI |

Reuse existing GitHub Actions and SSH runner. The Raspberry Pi remains an administration host. No new test framework, permanent server, mandatory coverage percentage, generic fuzzing suite, large mock service, elaborate branching model or approval bureaucracy unless a concrete defect or risk justifies it. Property/fuzz tests are optional targeted tools, especially for untrusted parsing. Prefer the upstream implementation to a new protocol/crypto implementation.

## Definition of done

- Expected behavior defined and focused test/acceptance check passed.
- Relevant regression tests passed; actual build job succeeded (not skipped) where applicable.
- Physical evidence for hardware-sensitive behavior; measure before and after performance changes.
- No weakened certificate/crypto checks, secrets in logs, uncontrolled data changes or unreviewed account interaction.
- Record meaningful architectural decisions, test outcomes and outstanding limitations in existing documentation. Routine small changes need only a clear commit message and test evidence.

## Consequences and limits

Keep the scope single-user, single-account and single-device by default. Do not build multi-tenancy, cloud services, enterprise administration, analytics or deployment automation without demonstrated need. Prioritize a small usable messaging client over feature parity; iterate on media, history and UI according to actual use. Personal use does not remove the need for safe credential storage, data integrity, bounded resources, rollback and explicit authorization for live account tests. Unsupported iOS 9 and unofficial service access remain risks. This ADR does not close G4–G7 or grant release approval. The existing roadmap and qualification record remain authoritative for scope and evidence.

Next: P1.1/P1.2 offline message and session persistence tests using the existing native build chain.
