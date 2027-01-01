// SPDX-License-Identifier: GPL-3.0-or-later
//! Integration tests for sigmaos-chcpu.

use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_sigmaos-chcpu"))
}

#[test]
fn no_args_is_bad_usage() {
    let o = bin().output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("bad usage"));
}

#[test]
fn bare_double_dash_is_silent_failure() {
    // `chcpu --` → cmd unset → rc = -EINVAL → exit 1, no output.
    let o = bin().arg("--").output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(o.stdout.is_empty());
    assert!(o.stderr.is_empty());
}

#[test]
fn help_and_version() {
    for a in ["--help", "-h", "--version", "-V"] {
        let o = bin().arg(a).output().unwrap();
        assert_eq!(o.status.code(), Some(0), "{a}");
        if matches!(a, "--version" | "-V") {
            assert!(String::from_utf8_lossy(&o.stdout).contains("SigmaOS"));
        }
    }
}

#[test]
fn enable_cpu0_reports_status() {
    let o = bin().args(["-e", "0"]).output().unwrap();
    // cpu0 is not hot pluggable on this host → warnx on stderr, rc 64.
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("CPU 0 is not hot pluggable"), "{err}");
    assert_eq!(o.status.code(), Some(64));
}

#[test]
fn cpu_out_of_range_is_invalid_number() {
    let o = bin().args(["-e", "999999"]).output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("invalid CPU number in CPU list: 999999"));
}

#[test]
fn malformed_cpu_list_is_parse_error() {
    let o = bin().args(["-e", "bogus"]).output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("failed to parse CPU list: bogus"));
}

#[test]
fn equals_form_parses_whole_token() {
    // argv[optind-1] quirk: "--enable=1" is parsed literally as a cpulist.
    let o = bin().args(["--enable=1"]).output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("failed to parse CPU list: --enable=1"));
}

#[test]
fn attached_short_parses_whole_token() {
    let o = bin().arg("-e1").output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("failed to parse CPU list: -e1"));
}

#[test]
fn mutually_exclusive_cpu_options() {
    let o = bin().args(["-e", "1", "-d", "0"]).output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains(
        "mutually exclusive arguments: --configure --disable --enable --deconfigure --dispatch"
    ));
}

#[test]
fn rescan_unsupported_on_this_system() {
    let o = bin().arg("-r").output().unwrap();
    // /sys/devices/system/cpu/rescan absent here → rc 1.
    assert_eq!(o.status.code(), Some(1));
}

#[test]
fn dispatch_unsupported_on_this_system() {
    for m in ["horizontal", "vertical", "bogus"] {
        let o = bin().args(["-p", m]).output().unwrap();
        if m == "bogus" {
            assert_eq!(o.status.code(), Some(1));
            assert!(String::from_utf8_lossy(&o.stderr).contains("unsupported argument: bogus"));
        } else {
            assert_eq!(o.status.code(), Some(1));
            assert!(String::from_utf8_lossy(&o.stderr)
                .contains("does not support setting the dispatching mode"));
        }
    }
}

#[test]
fn unknown_option_is_getopt_error() {
    let o = bin().arg("-x").output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("invalid option"));
}
