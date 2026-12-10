# Contributing to obviouslydarwin

obviouslydarwin is for the **Galaxy S25 FE (`SM-S731B`) only**. Fixes and features for the S25 FE are welcome here.
Ports, device requests and fixes for any other phone go to **[OneiOS](https://github.com/akshaynexus/OneiOS)**, which
supports many phones; this repository does not take them.

[AGENTS.md](AGENTS.md) has the working rules that people and AI agents both follow.

## How to send a PR

1. Fork, branch from `main`, keep the branch focused (one fix or one feature).
2. Commit with explicit paths (`git commit -- <your paths>`), never `git add -A`.
3. Every change updates its docs in the same commit: [AGENTS.md](AGENTS.md) has the change-to-doc table. Edit the
   page that states a fact instead of appending a newer paragraph below it.
4. Prove it: host tests (`runtime/host-tests.sh` and the commands in AGENTS.md), and an S25 FE session for anything
   that runs on the phone. Say what ran and what did not: "not run on the phone" is honest, silence is not.
5. Open the PR against `obviouslyvoid/obviouslydarwin` `main`. A general fix that is not S25 FE-specific is better
   sent to OneiOS first; it reaches this repository with the next upstream merge.

Hard rules: no Apple files in git (IPSWs, kernelcaches, kexts, `kernel.kc`: fetch scripts put them in `out/` and
`inputs/`, both gitignored); no Python (use `oneios-tool`, the Rust tool, or plain POSIX shell); no change to another
phone's defaults for the S25 FE's sake.
