// SPDX-License-Identifier: GPL-3.0-or-later
//! `chcpu` — configure CPUs in a multi-processor system.
//!
//! Faithful port of util-linux 2.41.3 `sys-utils/chcpu.c`.

#![forbid(unsafe_code)]

use sigmaos_chcpu as cc;
use std::env;
use std::os::unix::ffi::OsStrExt;
use std::process::exit;
use std::sync::OnceLock;

static ARGV0: OnceLock<Vec<u8>> = OnceLock::new();
static PROG: OnceLock<Vec<u8>> = OnceLock::new();

fn argv0_raw() -> &'static [u8] {
    ARGV0.get().map(Vec::as_slice).unwrap_or(b"chcpu")
}
fn prog() -> &'static [u8] {
    PROG.get().map(Vec::as_slice).unwrap_or(b"chcpu")
}

const USAGE_SUFFIX: &str = " [options]\n\nConfigure CPUs in a multi-processor system.\n\nOptions:\n -e, --enable <cpu-list>       enable cpus\n -d, --disable <cpu-list>      disable cpus\n -c, --configure <cpu-list>    configure cpus\n -g, --deconfigure <cpu-list>  deconfigure cpus\n -p, --dispatch <mode>         set dispatching mode\n -r, --rescan                  trigger rescan of cpus\n -h, --help                    display this help\n -V, --version                 display version\n\nFor more details see chcpu(8).\n";

const VERSION: &str = "chcpu from util-linux 2.41.3\n";

fn usage() -> ! {
    let mut b = Vec::new();
    b.extend_from_slice(b"\nUsage:\n ");
    b.extend_from_slice(prog());
    b.extend_from_slice(USAGE_SUFFIX.as_bytes());
    cc::stdout_write_bytes(&b);
    cc::close_stdout_or_exit(0);
}

fn version() -> ! {
    cc::stdout_write(VERSION);
    cc::close_stdout_or_exit(0);
}

/// `errtryhelp`: diagnostic + Try-line then exit 1.
fn gopt_err(msg: &[u8]) -> ! {
    let mut b = Vec::with_capacity(argv0_raw().len() + msg.len() + 3);
    b.extend_from_slice(argv0_raw());
    b.extend_from_slice(b": ");
    b.extend_from_slice(msg);
    b.push(b'\n');
    cc::stderr_write_bytes(&b);
    let mut t = Vec::new();
    t.extend_from_slice(b"Try '");
    t.extend_from_slice(prog());
    t.extend_from_slice(b" --help' for more information.\n");
    cc::stderr_write_bytes(&t);
    exit(1);
}

/// Long option table in declaration order: (name, char, required_arg).
const LONGOPTS: &[(&str, u8, bool)] = &[
    ("configure", b'c', true),
    ("deconfigure", b'g', true),
    ("disable", b'd', true),
    ("dispatch", b'p', true),
    ("enable", b'e', true),
    ("help", b'h', false),
    ("rescan", b'r', false),
    ("version", b'V', false),
];

/// `ul_excl_t` row { 'c','d','e','g','p' } — ASCII order.
const EXCL_CHARS: &[u8] = b"cdegp";

/// Canonical long name for each char in EXCL_CHARS row order.
fn excl_name(c: u8) -> &'static str {
    match c {
        b'c' => "configure",
        b'd' => "disable",
        b'e' => "enable",
        b'g' => "deconfigure",
        b'p' => "dispatch",
        _ => unreachable!(),
    }
}

struct State {
    cmd: Option<cc::Cmd>,
    cpu_set: cc::CpuSet,
    /// bitmask of seen EXCL_CHARS members
    excl_seen: u8,
    /// number of non-option operands (for `argc != optind`)
    operands: usize,
}

/// `err_exclusive_options(c, ...)`: if `c` conflicts with an already
/// seen group member, print the whole row and exit 1. Otherwise mark.
fn excl_check(st: &mut State, c: u8) {
    let pos = EXCL_CHARS.iter().position(|&x| x == c);
    let Some(pos) = pos else { return };
    let bit = 1u8 << pos;
    if st.excl_seen & !bit != 0 {
        let mut m = b"mutually exclusive arguments:".to_vec();
        for &e in EXCL_CHARS {
            m.push(b' ');
            m.push(b'-');
            m.push(b'-');
            m.extend_from_slice(excl_name(e).as_bytes());
        }
        cc::errx_b(1, &m);
    }
    st.excl_seen |= bit;
}

/// `cpu_parse(argv[optind-1], ...)`: cpulist_parse(fail=1).
fn cpu_parse_arg(st: &mut State, raw: &[u8]) {
    match cc::cpu_parse(raw, &mut st.cpu_set) {
        Ok(()) => {}
        Err(2) => {
            let mut m = b"invalid CPU number in CPU list: ".to_vec();
            m.extend_from_slice(raw);
            cc::errx_b(1, &m);
        }
        Err(_) => {
            let mut m = b"failed to parse CPU list: ".to_vec();
            m.extend_from_slice(raw);
            cc::errx_b(1, &m);
        }
    }
}

/// Dispatch mode: strcmp against the raw element.
fn dispatch_arg(raw: &[u8]) -> cc::Cmd {
    if raw == b"horizontal" {
        cc::Cmd::DispatchHorizontal
    } else if raw == b"vertical" {
        cc::Cmd::DispatchVertical
    } else {
        let mut m = b"unsupported argument: ".to_vec();
        m.extend_from_slice(raw);
        cc::errx_b(1, &m);
    }
}

/// getopt_long("c:d:e:g:hp:rV") emulation — permuting;
/// `POSIXLY_CORRECT` stops at the first non-option.
/// `arg_elem` is what `argv[optind - 1]` would be for required-arg
/// options: the consumed element for separate args, the whole option
/// element for attached args.
fn getopt(args: &[Vec<u8>], st: &mut State) {
    let posix = env::var_os("POSIXLY_CORRECT").is_some();
    let mut i = 0usize;
    let mut boundary = false;
    while i < args.len() {
        let a = &args[i];
        if boundary {
            st.operands += 1;
            i += 1;
            continue;
        }
        let b = a.as_slice();
        if b == b"--" {
            boundary = true;
            i += 1;
            continue;
        }
        if b.len() <= 1 || b[0] != b'-' {
            if posix {
                st.operands += args.len() - i;
                break;
            }
            st.operands += 1;
            i += 1;
            continue;
        }
        if b[1] == b'-' {
            // long option
            let body = &b[2..];
            let eq = body.iter().position(|&c| c == b'=');
            let (name, attached) = match eq {
                Some(pp) => (&body[..pp], Some(&body[pp + 1..])),
                None => (body, None),
            };
            let mut cands: Vec<&'static str> = Vec::new();
            for (lname, _, _) in LONGOPTS {
                if lname.as_bytes().starts_with(name) {
                    cands.push(*lname);
                }
            }
            let chosen = if cands.len() == 1 {
                cands[0]
            } else if cands.iter().any(|l| l.as_bytes() == name) {
                *cands.iter().find(|l| l.as_bytes() == name).unwrap()
            } else if cands.is_empty() {
                let mut m = Vec::with_capacity(b.len() + 22);
                m.extend_from_slice(b"unrecognized option '");
                m.extend_from_slice(b);
                m.push(b'\'');
                gopt_err(&m);
            } else {
                let mut m = Vec::with_capacity(b.len() + 60);
                m.extend_from_slice(b"option '");
                m.extend_from_slice(b);
                m.extend_from_slice(b"' is ambiguous; possibilities:");
                for c in &cands {
                    m.extend_from_slice(b" '--");
                    m.extend_from_slice(c.as_bytes());
                    m.push(b'\'');
                }
                gopt_err(&m);
            };
            let (_, ch, req) = *LONGOPTS.iter().find(|(l, _, _)| *l == chosen).unwrap();
            let mut arg_elem: Option<Vec<u8>> = None;
            if let Some(v) = attached {
                if !req {
                    let mut m = Vec::with_capacity(chosen.len() + 40);
                    m.extend_from_slice(b"option '--");
                    m.extend_from_slice(chosen.as_bytes());
                    m.extend_from_slice(b"' doesn't allow an argument");
                    gopt_err(&m);
                }
                // argv[optind-1] is the whole "--name=value" element.
                arg_elem = Some(b.to_vec());
                let _ = v;
            } else if req {
                i += 1;
                if i >= args.len() {
                    let mut m = Vec::with_capacity(chosen.len() + 30);
                    m.extend_from_slice(b"option '--");
                    m.extend_from_slice(chosen.as_bytes());
                    m.extend_from_slice(b"' requires an argument");
                    gopt_err(&m);
                }
                arg_elem = Some(args[i].clone());
            }
            excl_check(st, ch);
            apply(st, ch, arg_elem.as_deref());
            i += 1;
            continue;
        }
        // short cluster — getopt string "c:d:e:g:hp:rV"
        let mut j = 1usize;
        while j < b.len() {
            let c = b[j];
            let (ch, req) = match c {
                b'c' | b'd' | b'e' | b'g' | b'p' => (c, true),
                b'h' | b'r' | b'V' => (c, false),
                _ => {
                    let mut bytes = argv0_raw().to_vec();
                    bytes.extend_from_slice(b": invalid option -- '");
                    bytes.push(c);
                    bytes.extend_from_slice(b"'\n");
                    cc::stderr_write_bytes(&bytes);
                    let mut t = Vec::new();
                    t.extend_from_slice(b"Try '");
                    t.extend_from_slice(prog());
                    t.extend_from_slice(b" --help' for more information.\n");
                    cc::stderr_write_bytes(&t);
                    exit(1);
                }
            };
            let arg_elem: Option<Vec<u8>> = if req {
                if j + 1 < b.len() {
                    // attached rest-of-cluster: argv[optind-1] = whole element
                    Some(b.to_vec())
                } else {
                    i += 1;
                    if i >= args.len() {
                        let mut m = Vec::with_capacity(40);
                        m.extend_from_slice(b"option requires an argument -- '");
                        m.push(c);
                        m.push(b'\'');
                        gopt_err(&m);
                    }
                    Some(args[i].clone())
                }
            } else {
                None
            };
            excl_check(st, ch);
            apply(st, ch, arg_elem.as_deref());
            if req {
                j = b.len();
            }
            j += 1;
        }
        i += 1;
    }
}

fn apply(st: &mut State, ch: u8, arg: Option<&[u8]>) {
    match ch {
        b'c' => {
            st.cmd = Some(cc::Cmd::Configure);
            cpu_parse_arg(st, arg.unwrap_or(b""));
        }
        b'd' => {
            st.cmd = Some(cc::Cmd::Disable);
            cpu_parse_arg(st, arg.unwrap_or(b""));
        }
        b'e' => {
            st.cmd = Some(cc::Cmd::Enable);
            cpu_parse_arg(st, arg.unwrap_or(b""));
        }
        b'g' => {
            st.cmd = Some(cc::Cmd::Deconfigure);
            cpu_parse_arg(st, arg.unwrap_or(b""));
        }
        b'p' => st.cmd = Some(dispatch_arg(arg.unwrap_or(b""))),
        b'r' => st.cmd = Some(cc::Cmd::Rescan),
        b'h' => usage(),
        b'V' => version(),
        _ => unreachable!(),
    }
}

fn basename(a0: &[u8]) -> Vec<u8> {
    match a0.iter().rposition(|&c| c == b'/') {
        Some(i) => a0[i + 1..].to_vec(),
        None => a0.to_vec(),
    }
}

fn main() {
    let raw0: Vec<u8> = env::args_os()
        .next()
        .map(|s| s.as_bytes().to_vec())
        .unwrap_or_else(|| b"chcpu".to_vec());
    let _ = ARGV0.set(raw0);
    let _ = PROG.set(basename(argv0_raw()));
    cc::set_prog(prog());
    cc::init();

    let maxcpus = cc::get_max_number_of_cpus();
    if maxcpus < 1 {
        cc::errx_b(1, b"cannot determine NR_CPUS; aborting");
    }
    let maxcpus = maxcpus as usize;

    // cpu_set: "online" file cpulist when present, else empty CPU_ALLOC.
    let mut cpu_set = if cc::access_name("online") {
        match cc::read_online_cpulist(maxcpus) {
            Ok(s) => s,
            Err(e) => {
                // ul_path_cpuparse failure leaves cpu_set NULL ->
                // "cpuset_alloc failed" with errno=EINVAL preserved.
                cc::err_errno_b(1, b"cpuset_alloc failed", e)
            }
        }
    } else {
        cc::CpuSet::for_nbits(cc::cpuset_nbits(cc::cpu_alloc_size(maxcpus)))
    };

    let args: Vec<Vec<u8>> = env::args_os()
        .skip(1)
        .map(|a| a.as_bytes().to_vec())
        .collect();
    let mut st = State {
        cmd: None,
        cpu_set: std::mem::replace(&mut cpu_set, cc::CpuSet::for_nbits(0)),
        excl_seen: 0,
        operands: 0,
    };
    getopt(&args, &mut st);

    // (argc == 1) || (argc != optind) -> bad usage.
    if args.is_empty() || st.operands > 0 {
        cc::warnx("bad usage");
        cc::tryhelp_exit(1);
    }

    let rc = match st.cmd {
        Some(cc::Cmd::Enable) => cc::cpu_enable(&st.cpu_set, maxcpus, true),
        Some(cc::Cmd::Disable) => cc::cpu_enable(&st.cpu_set, maxcpus, false),
        Some(cc::Cmd::Configure) => cc::cpu_configure(&st.cpu_set, maxcpus, true),
        Some(cc::Cmd::Deconfigure) => cc::cpu_configure(&st.cpu_set, maxcpus, false),
        Some(cc::Cmd::Rescan) => cc::cpu_rescan(),
        Some(cc::Cmd::DispatchHorizontal) => cc::cpu_set_dispatch(0),
        Some(cc::Cmd::DispatchVertical) => cc::cpu_set_dispatch(1),
        None => -libc::EINVAL,
    };

    let code = if rc == 0 {
        0
    } else if rc < 0 {
        1
    } else {
        cc::CHCPU_EXIT_SOMEOK
    };
    cc::close_stdout_or_exit(code);
}
