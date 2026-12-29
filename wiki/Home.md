# SigmaOS-chcpu

`chcpu` — configure CPUs in a multi-processor system. Faithful Rust port
of the util-linux `chcpu(8)` tool (util-linux 2.41.3 `sys-utils/chcpu.c`
plus the `lib/cpuset.c`/`lib/path.c` semantics it depends on), verified
byte-identical against the system util-linux oracle — stdout, stderr,
and exit codes.

## Usage

```sh
sigmaos-chcpu --enable 0-3
sigmaos-chcpu --disable 4
sigmaos-chcpu --rescan
```

## Options

| Option | Effect |
| --- | --- |
| `-e`, `--enable <cpu-list>` | Online the listed CPUs via sysfs `online` |
| `-d`, `--disable <cpu-list>` | Offline the listed CPUs |
| `-c`, `--configure <cpu-list>` | Set `configure` on listed CPUs |
| `-g`, `--deconfigure <cpu-list>` | Clear `configure` on listed CPUs |
| `-p`, `--dispatch <mode>` | `horizontal` or `vertical` dispatching mode |
| `-r`, `--rescan` | Trigger a CPU rescan |

CPU lists use full `cpulist_parse` semantics: ranges, strides (`a-b:s`),
out-of-range handling, and `fail=1` invalid-number errors.

## Fidelity notes

- Permuting `getopt_long` replica with unique-prefix abbreviation and
  the mutual-exclusion group `{c,d,e,g,p}`; honors `POSIXLY_CORRECT`.
- `argv[optind-1]` fidelity: `--enable=1` / `-e1` parse the whole token.
- Diagnostics are byte-oriented; non-UTF8 argv prints raw bytes and every
  exit path flushes stdout like C stdio (`/dev/full` → `write error`).

## Verification

- 186 CLI invocations + 55 edge cases + 39 cpulist edge cases — all
  byte-identical to the oracle.
- `cargo test`: 12 integration tests green; `cargo clippy
  --all-targets -- -D warnings` and `cargo fmt --check` clean.

## Links

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-chcpu)
- [Component registry page](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki/Component-SigmaOS-chcpu)
- License: GPL-3.0-or-later
