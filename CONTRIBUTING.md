# Contributing to obviouslydarwin

obviouslydarwin focuses on the **Galaxy S25 FE**, with documented tests on `SM-S731B`. Fixes that benefit the S25 FE are welcome
here, including fixes to shared code. Send ports and changes specific to other phones to
[OneiOS](https://github.com/akshaynexus/OneiOS).

[AGENTS.md](AGENTS.md) has the working rules that people and AI agents both follow.

## How to send a PR

1. Fork, branch from `main`, keep the branch focused (one fix or one feature).
2. Commit with explicit paths (`git commit -- <your paths>`), never `git add -A`.
3. Every change updates its docs in the same commit: [AGENTS.md](AGENTS.md) has the change-to-doc table. Edit the
   page that states a fact instead of appending a newer paragraph below it.
4. Run the relevant host tests (`runtime/host-tests.sh` and the commands in [AGENTS.md](AGENTS.md)). For changes
   that affect phone behavior, test on an S25 FE and report the firmware, iOS build, runtime version, and result.
   If a phone check is still needed, say which one.
5. Open the PR against `obviouslyvoid/obviouslydarwin` `main`.

Hard rules: no Apple files in git (IPSWs, kernelcaches, kexts, `kernel.kc`: fetch scripts put them in `out/` and
`inputs/`, both gitignored); no Python (use `oneios-tool`, the Rust tool, or plain POSIX shell); no change to another
phone's defaults for the S25 FE's sake.
