# SigmaOS-chcpu

chcpu — configure CPUs in a multi-processor system (util-linux port)

**Status:** stable · GPL-3.0-or-later

## Component Contract

- **Provides:** `sigmaos-chcpu`
- **Depends on:** none declared

## Overview

`chcpu` — configure CPUs in a multi-processor system. Faithful Rust port
of the util-linux `chcpu(8)` tool, verified byte-identical against the
system util-linux 2.41.3 oracle (stdout, stderr, and exit codes).

## Features

- `-e/--enable`, `-d/--disable`, `-c/--configure`,
  `-g/--deconfigure` `<cpu-list>` — per-CPU sysfs `online`/`configure`
  writes with already-enabled/disabled/configured detection
- `-p/--dispatch <mode>` — `horizontal`/`vertical` dispatching mode
- `-r/--rescan` — trigger CPU rescan
- Full `cpulist_parse` semantics (ranges, strides `a-b:s`, out-of-range
  handling, `fail=1` invalid-number errors)
- Permuting `getopt_long` replica with unique-prefix abbreviation,
  mutual-exclusion group `{c,d,e,g,p}`, `POSIXLY_CORRECT` support
- `argv[optind-1]` fidelity: `--enable=1` / `-e1` parse the whole token

## Usage

```sh
sigmaos-chcpu --enable 0-3
sigmaos-chcpu --disable 4
sigmaos-chcpu --rescan
```

## License

GPL-3.0-or-later

## See Also

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-chcpu)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
