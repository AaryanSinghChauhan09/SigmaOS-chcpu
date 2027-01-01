# STATUS — SigmaOS-chcpu

- Port of util-linux 2.41.3 `sys-utils/chcpu.c` (391 lines) +
  `lib/cpuset.c` + `lib/path.c` semantics.
- Oracle: system `chcpu` (util-linux 2.41.3).
- Differential verification: **186 CLI invocations + 55 edge cases +
  39 cpulist edge cases — all byte-identical** (stdout, stderr, rc),
  including `POSIXLY_CORRECT`, `/dev/full`, non-UTF8 args, argv[0]
  variants.
- Tests: 12 integration tests green; `cargo clippy -- -D warnings` and
  `cargo fmt --check` clean.
- Known limits: `cpu_enable`/`cpu_configure` write paths are
  EPERM-gated for non-root (verified up to the syscall boundary);
  `onlinecpus` is never populated, matching upstream dead checks.

<!-- sigmaos-whats-next:begin -->

## What's next

- **Declared maturity:** `stable`
- Regression-watch: keep parity audits green, respond to fleet issues, and document behavior changes in `wiki/`.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

<!-- sigmaos-whats-next:end -->
