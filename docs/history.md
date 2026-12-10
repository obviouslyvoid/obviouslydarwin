# Removed working notes

These were working notes from the upstream project's development sessions: agent handoffs, to-do lists, plans,
one-off research reports and benchmarks. They were removed from `docs/` because they are diaries, not reference
documentation (see `AGENTS.md`, "Documentation"). Code comments and docs that cite one of them now point here.

Every note is still in git history. To read one:

```sh
git show 232556c:docs/<name>.md
```

`232556c` is the last commit that has all of them. Facts that are still true and still matter belong in the
reference page for their area (`hardware.md`, `gpu.md`, `booter.md`, `building.md`, a device page under `devices/`),
not back in a note.

## agents

Agent ownership and an append-only log of the upstream maintainer's agent sessions (board notes of 2026-11-10,
decisions, per-agent findings). Cited for the S24 Ultra's board facts and several owner decisions.

## fork-backport

The upstream maintainer's runbook for auditing community forks and backporting their changes with several agents
(2026-11-29), including the tracker sync step ("Phase 4").

## handoff-2026-11-23

Handoff between two of the upstream maintainer's machines (the Mac session to the build laptop), 2026-11-23.

## handoff-2026-11-25

Handoff of 2026-11-25: the upstream Mac session moving to another laptop.

## migration-24b156-2026-12-04

The S24 Ultra's Data store upgrade from iOS 27.0.1 (24A446) to 27.2.1 (24B156) on 2026-12-04: timings, the session
boot argument and the proof lines.

## newtodo

Paused-work list (2026-11-13 to 2026-11-16): what was done, what was next, how to resume, and numbered faults
(for example "fault 2", the power key) cited from code comments.

## phone-benchmark

Native-display benchmark results on the S24 Ultra.

## plan

The original engineering plan for running iOS 27 as a OneOS-style guest on the Galaxy S24 Ultra. Code comments cite
its numbered sections (for example 5.2, 5.5) for why xnuhost's host drivers replace Droid-VM's virtio models.

## plan-ios-first-session

Design research for making iOS the main system of a session (`session-mode=takeover`, 2026-11-23): what of One UI
still runs beside iOS and what it costs.

## ports-2026-11-25-gpu

Research of 2026-11-25: other ports' fixes for the S24 Ultra's GPU, heat and stability.

## ports-2026-11-25-hw

Research of 2026-11-25: what to take from other iOS-on-Android ports for the S24 Ultra's open hardware areas.

## rust-build-benchmark

Shell versus Rust build timings from the build migration.

## s25-ultra-performance-backport

Validation plan for backporting the S25 Ultra fork's performance changes.

## s26-ultra-backport-audit

Audit of the Galaxy S26 Ultra fork's changes for backporting.

## todo

The upstream to-do list.

## xclipse-test-candidate

How to build and test the Xclipse RadeonSI test candidate (A56 / A57) from upstream PR #155.

## releases

The upstream maintainer's release runbook and log, removed from `releases.md`: CI and releases, the kernel in a
release, the SAPD kit, building a package on a Mac, how the OneOS fork consumes a package, the list of OneiOS releases
and the steps of cutting one. Read it with `git show 410e546:docs/releases.md`.
