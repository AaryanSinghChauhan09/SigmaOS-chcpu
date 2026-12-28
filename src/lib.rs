// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS-chcpu engine — faithful port of util-linux 2.41.3
//! `sys-utils/chcpu.c` (391 lines) + lib/cpuset.c + lib/path.c semantics.
//!
//! `unsafe` is used for the libc calls — no safe-std equivalent exists.

#![warn(missing_docs)]

use std::ffi::CStr;
use std::sync::OnceLock;

static PROG: OnceLock<Vec<u8>> = OnceLock::new();

/// Set the program name used in diagnostics (raw argv bytes).
pub fn set_prog(name: &[u8]) {
    let _ = PROG.set(name.to_vec());
}

fn prog() -> &'static [u8] {
    PROG.get().map(Vec::as_slice).unwrap_or(b"switch_root")
}

/// Write bytes to the real glibc `stdout` FILE.
pub fn stdout_write_bytes(b: &[u8]) {
    if b.is_empty() {
        return;
    }
    // SAFETY: stdout is a valid FILE*; fwrite on a plain buffer.
    unsafe {
        libc::fwrite(b.as_ptr() as *const libc::c_void, 1, b.len(), stdout);
    }
}

/// Write a string to stdout.
pub fn stdout_write(s: &str) {
    stdout_write_bytes(s.as_bytes());
}

extern "C" {
    /// The real glibc `stdout` global.
    static stdout: *mut libc::FILE;
}

/// Write bytes to stderr without panicking.
pub fn stderr_write_bytes(s: &[u8]) {
    use std::io::Write;
    let mut e = std::io::stderr().lock();
    let _ = e.write_all(s);
    let _ = e.flush();
}

/// Write a string to stderr without panicking.
pub fn stderr_write(s: &str) {
    stderr_write_bytes(s.as_bytes());
}

/// `warnx`: `<prog>: <msg>`.
pub fn warnx(msg: &str) {
    warnx_b(msg.as_bytes());
}

/// `warnx` on raw bytes — C `%s` writes bytes verbatim.
pub fn warnx_b(msg: &[u8]) {
    let mut b = Vec::with_capacity(prog().len() + msg.len() + 3);
    b.extend_from_slice(prog());
    b.extend_from_slice(b": ");
    b.extend_from_slice(msg);
    b.push(b'\n');
    stderr_write_bytes(&b);
}

/// `warn`: `<prog>: <msg>: <strerror(errno)>` with the given errno.
pub fn warn_errno(msg: &str, errno: i32) {
    warn_errno_b(msg.as_bytes(), errno);
}

/// `warn` on raw bytes.
pub fn warn_errno_b(msg: &[u8], errno: i32) {
    let mut b = Vec::with_capacity(prog().len() + msg.len() + 40);
    b.extend_from_slice(prog());
    b.extend_from_slice(b": ");
    b.extend_from_slice(msg);
    b.extend_from_slice(b": ");
    b.extend_from_slice(&errno_str_b(errno));
    b.push(b'\n');
    stderr_write_bytes(&b);
}

/// `warn` reading the current errno — call immediately after the
/// failing libc call, before any formatting can clobber it.
pub fn warn_now(msg: &str) {
    warn_now_b(msg.as_bytes());
}

/// `warn_now` on raw bytes.
pub fn warn_now_b(msg: &[u8]) {
    warn_errno_b(msg, errno_now());
}

/// `errx`: `<prog>: <msg>` then exit `code`.
pub fn errx(code: i32, msg: &str) -> ! {
    errx_b(code, msg.as_bytes())
}

/// `errx` on raw bytes.
pub fn errx_b(code: i32, msg: &[u8]) -> ! {
    let mut b = Vec::with_capacity(prog().len() + msg.len() + 3);
    b.extend_from_slice(prog());
    b.extend_from_slice(b": ");
    b.extend_from_slice(msg);
    b.push(b'\n');
    stderr_write_bytes(&b);
    std::process::exit(code);
}

/// `err`: `<prog>: <msg>: <strerror(errno)>` then exit `code`.
pub fn err_errno(code: i32, msg: &str, errno: i32) -> ! {
    err_errno_b(code, msg.as_bytes(), errno)
}

/// `err` on raw bytes.
pub fn err_errno_b(code: i32, msg: &[u8], errno: i32) -> ! {
    let mut b = Vec::with_capacity(prog().len() + msg.len() + 40);
    b.extend_from_slice(prog());
    b.extend_from_slice(b": ");
    b.extend_from_slice(msg);
    b.extend_from_slice(b": ");
    b.extend_from_slice(&errno_str_b(errno));
    b.push(b'\n');
    stderr_write_bytes(&b);
    std::process::exit(code);
}

/// Bare `Try 'prog --help' ...` line then exit `code`.
pub fn tryhelp_exit(code: i32) -> ! {
    let mut b = Vec::new();
    b.extend_from_slice(b"Try '");
    b.extend_from_slice(prog());
    b.extend_from_slice(b" --help' for more information.\n");
    stderr_write_bytes(&b);
    std::process::exit(code);
}

/// `errtryhelp`: diagnostic + Try-line then exit `code`.
pub fn errtryhelp(code: i32, msg: &str) -> ! {
    warnx(msg);
    tryhelp_exit(code);
}

/// `strerror(3)` text.
pub fn errno_str(e: i32) -> String {
    String::from_utf8_lossy(&errno_str_b(e)).into_owned()
}

/// `strerror(3)` raw bytes.
pub fn errno_str_b(e: i32) -> Vec<u8> {
    // SAFETY: strerror returns a pointer to a static/thread-local
    // buffer; contents are copied out immediately.
    unsafe {
        let p = libc::strerror(e);
        if p.is_null() {
            Vec::new()
        } else {
            CStr::from_ptr(p).to_bytes().to_vec()
        }
    }
}

fn errno_now() -> i32 {
    // SAFETY: thread-local errno.
    unsafe { *libc::__errno_location() }
}

/// Flush stdout; `Err(errno)` on pending write error (`close_stdout`).
pub fn flush_stdout() -> Result<(), i32> {
    // SAFETY: stdout is a valid FILE* for the process lifetime.
    unsafe {
        if libc::ferror(stdout) != 0 {
            return Err(errno_now());
        }
        libc::fflush(stdout);
        if libc::ferror(stdout) != 0 {
            return Err(errno_now());
        }
    }
    Ok(())
}

/// `close_stdout_atexit` behaviour.
pub fn close_stdout_or_exit(code: i32) -> ! {
    if let Err(e) = flush_stdout() {
        if e == 0 {
            let mut b = Vec::new();
            b.extend_from_slice(prog());
            b.extend_from_slice(b": write error\n");
            stderr_write_bytes(&b);
        } else {
            let mut m = Vec::new();
            m.extend_from_slice(b"write error");
            err_errno_b(1, &m, e);
        }
    }
    std::process::exit(code);
}

/// Apply the locale from the environment.
pub fn init() {
    // SAFETY: setlocale is a plain libc call.
    unsafe {
        libc::setlocale(libc::LC_ALL, c"".as_ptr());
    }
}

/// C `isspace(3)` for ASCII bytes.
pub fn is_space_c(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

const EINVAL: i32 = libc::EINVAL;
const ERANGE: i32 = libc::ERANGE;

/// CPU bit set (cpu_set_t equivalent) — bit `i` = CPU `i`.
#[derive(Clone)]
pub struct CpuSet {
    bits: Vec<u64>,
    nbits: usize,
}

impl CpuSet {
    /// Create a set with `nbits` addressable CPUs.
    /// Create a set with `nbits` addressable CPUs.
    pub fn for_nbits(nbits: usize) -> Self {
        Self {
            bits: vec![0; nbits.div_ceil(64)],
            nbits,
        }
    }
    fn zero(&mut self) {
        self.bits.fill(0);
    }
    fn set(&mut self, cpu: usize) {
        self.bits[cpu / 64] |= 1u64 << (cpu % 64);
    }
    /// Test whether CPU `cpu` is in the set.
    pub fn isset(&self, cpu: usize) -> bool {
        cpu < self.nbits && (self.bits[cpu / 64] >> (cpu % 64)) & 1 == 1
    }
}

/// `nexttoken(q, sep)`: pointer just past the next `sep`, or None.
fn nexttoken(s: &[u8], from: usize, sep: u8) -> Option<usize> {
    s[from..]
        .iter()
        .position(|&c| c == sep)
        .map(|p| from + p + 1)
}

/// `nextnumber(str, &end, &result)`: strtoul base-10 at `from`.
/// Returns (value_as_u32, end_index) or Err on failure.
fn nextnumber(s: &[u8], from: usize) -> Result<(u32, usize), i32> {
    if from >= s.len() || !s[from].is_ascii_digit() {
        return Err(EINVAL);
    }
    let mut i = from;
    let mut val: u64 = 0;
    let mut overflow = false;
    while i < s.len() && s[i].is_ascii_digit() {
        let d = (s[i] - b'0') as u64;
        match val.checked_mul(10).and_then(|v| v.checked_add(d)) {
            Some(v) => val = v,
            None => overflow = true,
        }
        i += 1;
    }
    if overflow {
        return Err(ERANGE);
    }
    // (unsigned int) strtoul — truncate to 32 bits like C.
    Ok(((val & 0xFFFF_FFFF) as u32, i))
}

/// `cpulist_parse(str, set, setsize, fail)`.
///
/// Faithful port of lib/cpuset.c's pointer-based parser: `end` is the
/// strtoul endptr of the *last* `nextnumber` call and is only checked
/// once after the whole list — trailing junk inside an item is only
/// an error when it survives to the final item.
///
/// Returns Ok(()) on success, Err(1) on parse error, Err(2) when `fail`
/// is set and a CPU number does not fit the set (C's `return 2`).
#[allow(clippy::result_unit_err)] // mirrors C's -1/0 contract
pub fn cpulist_parse(s: &[u8], set: &mut CpuSet, fail: bool) -> Result<(), i32> {
    let max = set.nbits;
    set.zero();

    const NULL: usize = usize::MAX;
    let mut q = 0usize; // nexttoken result; NULL sentinel
    let mut end: usize = 0; // last nextnumber endptr (index)
    let mut end_valid = false;

    loop {
        let p = q;
        q = nexttoken(s, q, b',').unwrap_or(NULL);
        if p == NULL {
            break;
        }

        // nextnumber(p, &end, &a)
        let (mut a, e1) = nextnumber(s, p).map_err(|_| 1)?;
        end = e1;
        end_valid = true;
        let mut b = a;
        let mut stride: u32 = 1;
        let pp = e1; // p = end after first number

        // c1 = nexttoken(p, '-'), c2 = nexttoken(p, ',')
        let c1 = nexttoken(s, pp, b'-');
        let c2 = nexttoken(s, pp, b',');
        let before = |x: Option<usize>, y: Option<usize>| match (x, y) {
            (Some(u), Some(v)) => u < v,
            (Some(_), None) => true,
            _ => false,
        };

        if before(c1, c2) {
            // range: nextnumber(c1, &end, &b)
            let (bv, e2) = nextnumber(s, c1.unwrap()).map_err(|_| 1)?;
            end = e2;
            end_valid = true;
            b = bv;
            // stride: c1 = (*end && nexttoken(end, ':'))
            let c1s = if e2 < s.len() {
                nexttoken(s, e2, b':')
            } else {
                None
            };
            if before(c1s, c2) {
                let (sv, e3) = nextnumber(s, c1s.unwrap()).map_err(|_| 1)?;
                if sv == 0 {
                    return Err(1);
                }
                stride = sv;
                end = e3;
                end_valid = true;
            }
        }

        if a > b {
            return Err(1);
        }
        loop {
            if a as usize >= max {
                if fail {
                    return Err(2);
                }
                break; // fail == 0: out-of-range tail ignored
            }
            set.set(a as usize);
            a = a.wrapping_add(stride);
            if a > b {
                break;
            }
        }
        if q == NULL {
            break;
        }
    }

    // `if (end && *end) return 1` — only the LAST nextnumber's
    // endptr matters; *end != '\0' means index < len.
    if end_valid && end < s.len() {
        return Err(1);
    }
    Ok(())
}

// ------------------------------------------------------------------
// lib/cpuset.c sizing + lib/path.c sysfs helpers
// ------------------------------------------------------------------

/// `_PATH_SYS_CPU`
pub const SYS_CPU: &str = "/sys/devices/system/cpu";

/// `CPU_ALLOC_SIZE(ncpus)` bytes — observed formula: bits rounded up to
/// a 64-bit word boundary (ncpus/8 bytes, min granularity 8).
pub fn cpu_alloc_size(ncpus: usize) -> usize {
    ncpus.div_ceil(64) * 8
}

/// `cpuset_nbits(setsize)` = 8 * setsize.
pub fn cpuset_nbits(setsize: usize) -> usize {
    8 * setsize
}

/// `get_max_number_of_cpus()`: sched_getaffinity syscall loop,
/// doubling the mask from 2048 until it fits (cap 1M cpus).
pub fn get_max_number_of_cpus() -> i64 {
    let mut cpus: usize = 2048;
    loop {
        let setsize = cpu_alloc_size(cpus);
        let mut set = vec![0u8; setsize];
        // CPU_ZERO_S equivalent — buffer already zeroed.
        let n = unsafe { libc::syscall(libc::SYS_sched_getaffinity, 0, setsize, set.as_mut_ptr()) };
        if n < 0 {
            let e = errno_now();
            if e == libc::EINVAL && cpus < 1024 * 1024 {
                cpus *= 2;
                continue;
            }
            return n; // error: negative errno-ish; caller treats <1 as fatal
        }
        return n * 8;
    }
}

fn c_path(file: &str) -> std::ffi::CString {
    std::ffi::CString::new(format!("{SYS_CPU}/{file}")).unwrap()
}

fn access_f(file: &str) -> bool {
    let p = c_path(file);
    unsafe { libc::access(p.as_ptr(), libc::F_OK) == 0 }
}

/// `ul_path_access(pc, F_OK, path)` — plain relative name.
pub fn access_name(name: &str) -> bool {
    access_f(name)
}

/// `ul_path_read` + `ul_path_read_buffer`: open O_RDONLY|O_CLOEXEC,
/// read_all up to `bufsz - 1` bytes, strip one trailing '\n', NUL-term.
/// Returns Ok(bytes_without_nul) or Err(errno).
pub fn read_buffer(file: &str, bufsz: usize) -> Result<Vec<u8>, i32> {
    let p = c_path(file);
    let fd = unsafe { libc::open(p.as_ptr(), libc::O_RDONLY | libc::O_CLOEXEC) };
    if fd < 0 {
        return Err(errno_now());
    }
    let mut buf = vec![0u8; bufsz];
    let mut total = 0usize;
    let len = bufsz.saturating_sub(1);
    while total < len {
        let r = unsafe {
            libc::read(
                fd,
                buf.as_mut_ptr().add(total) as *mut libc::c_void,
                len - total,
            )
        };
        if r < 0 {
            let e = errno_now();
            unsafe { libc::close(fd) };
            return Err(e);
        }
        if r == 0 {
            break;
        }
        total += r as usize;
    }
    unsafe { libc::close(fd) };
    let mut data = buf[..total].to_vec();
    if data.last() == Some(&b'\n') {
        data.pop();
    }
    Ok(data)
}

/// `ul_path_cpuparse(..., islist=1)` for the "online" file:
/// buf len = maxcpus*7, cpulist_parse fail=0. Parse failure -> -EINVAL.
/// Returns the parsed CpuSet or Err(errno).
pub fn read_online_cpulist(maxcpus: usize) -> Result<CpuSet, i32> {
    let len = maxcpus * 7;
    let data = read_buffer("online", len)?;
    let setsize = cpu_alloc_size(maxcpus);
    let nbits = cpuset_nbits(setsize);
    let mut set = CpuSet::for_nbits(nbits);
    match cpulist_parse(&data, &mut set, false) {
        Ok(()) => Ok(set),
        Err(_) => Err(libc::EINVAL),
    }
}

/// `ul_path_readf_s32` -> `ul_path_scanf "%d"`: fscanf semantics.
/// Returns Some(value) on successful single conversion.
pub fn read_s32(file: &str) -> Option<i32> {
    let p = c_path(file);
    let f = unsafe { libc::fopen(p.as_ptr(), c"r".as_ptr()) };
    if f.is_null() {
        return None;
    }
    let mut x: libc::c_int = 0;
    let rc = unsafe { libc::fscanf(f, c"%d".as_ptr(), &mut x) };
    unsafe { libc::fclose(f) };
    if rc == 1 {
        Some(x)
    } else {
        None
    }
}

/// `ul_path_writef_string`/`ul_path_write_string`: open O_WRONLY|O_CLOEXEC,
/// write_all(str, strlen) — no newline — close, errno preserved.
/// Ok(()) on success, Err(errno) on failure.
pub fn write_string(file: &str, s: &str) -> Result<(), i32> {
    let p = c_path(file);
    let fd = unsafe { libc::open(p.as_ptr(), libc::O_WRONLY | libc::O_CLOEXEC) };
    if fd < 0 {
        return Err(errno_now());
    }
    let bytes = s.as_bytes();
    let mut off = 0usize;
    let mut rc = 0i32;
    while off < bytes.len() {
        let w = unsafe {
            libc::write(
                fd,
                bytes.as_ptr().add(off) as *const libc::c_void,
                bytes.len() - off,
            )
        };
        if w < 0 {
            rc = -1;
            break;
        }
        off += w as usize;
    }
    let e = errno_now();
    unsafe { libc::close(fd) };
    // errno = errsv restore — irrelevant since we return the value.
    let _ = e;
    if rc == 0 {
        Ok(())
    } else {
        Err(e)
    }
}

/// Buffered stdout line — C `printf` goes through stdio so write
/// errors surface at exit via `close_stdout_or_exit`.
fn out_line(msg: String) {
    let mut b = msg.into_bytes();
    b.push(b'\n');
    stdout_write_bytes(&b);
}

/// `cpu_parse()`: cpulist_parse(fail=1); Err(1) parse / Err(2) invalid.
pub fn cpu_parse(s: &[u8], set: &mut CpuSet) -> Result<(), i32> {
    cpulist_parse(s, set, true)
}

// ------------------------------------------------------------------
// chcpu.c command implementations
// ------------------------------------------------------------------

/// Command selected by the last cpu/dispatch/rescan option.
#[derive(Clone, Copy, PartialEq)]
pub enum Cmd {
    /// Enable command.
    Enable,
    /// Disable command.
    Disable,
    /// Configure command.
    Configure,
    /// Deconfigure command.
    Deconfigure,
    /// Rescan command.
    Rescan,
    /// DispatchHorizontal command.
    DispatchHorizontal,
    /// DispatchVertical command.
    DispatchVertical,
}

/// Exit status when some (but not all) CPUs failed: `CHCPU_EXIT_SOMEOK`.
pub const CHCPU_EXIT_SOMEOK: i32 = 64;

/// `cpu_enable(sys, cpu_set, setsize, enable)`.
/// `onlinecpus` is always NULL in this build (dead checks preserved).
pub fn cpu_enable(cpu_set: &CpuSet, maxcpus: usize, enable: bool) -> i32 {
    let mut fails = 0i64;
    let mut online = 0i32; // C: uninitialized; only meaningful after read
    let mut configured = -1i32;

    for cpu in 0..maxcpus {
        if !cpu_set.isset(cpu) {
            continue;
        }
        if !access_name(&format!("cpu{cpu}")) {
            warnx(&format!("CPU {cpu} does not exist"));
            fails += 1;
            continue;
        }
        if !access_name(&format!("cpu{cpu}/online")) {
            warnx(&format!("CPU {cpu} is not hot pluggable"));
            fails += 1;
            continue;
        }
        if let Some(v) = read_s32(&format!("cpu{cpu}/online")) {
            online = v;
        }
        if online == 1 && enable {
            out_line(format!("CPU {cpu} is already enabled"));
            continue;
        }
        if online == 0 && !enable {
            out_line(format!("CPU {cpu} is already disabled"));
            continue;
        }
        if access_name(&format!("cpu{cpu}/configure")) {
            if let Some(v) = read_s32(&format!("cpu{cpu}/configure")) {
                configured = v;
            }
        }
        if enable {
            match write_string(&format!("cpu{cpu}/online"), "1") {
                Err(e) if configured == 0 => {
                    warn_errno(&format!("CPU {cpu} enable failed (CPU is deconfigured)"), e);
                    fails += 1;
                }
                Err(e) => {
                    warn_errno(&format!("CPU {cpu} enable failed"), e);
                    fails += 1;
                }
                Ok(()) => out_line(format!("CPU {cpu} enabled")),
            }
        } else {
            // onlinecpus == NULL: last-enabled-CPU guard is dead code.
            match write_string(&format!("cpu{cpu}/online"), "0") {
                Err(e) => {
                    warn_errno(&format!("CPU {cpu} disable failed"), e);
                    fails += 1;
                }
                Ok(()) => out_line(format!("CPU {cpu} disabled")),
            }
        }
    }

    if fails == 0 {
        0
    } else if fails == maxcpus as i64 {
        -1
    } else {
        1
    }
}

/// `cpu_rescan()`: write "1" to the `rescan` sysfs file.
pub fn cpu_rescan() -> i32 {
    if !access_name("rescan") {
        errx(1, "This system does not support rescanning of CPUs");
    }
    if write_string("rescan", "1").is_err() {
        err_errno(1, "Failed to trigger rescan of CPUs", errno_now());
    }
    out_line("Triggered rescan of CPUs".to_string());
    0
}

/// `cpu_set_dispatch()`: write "0"/"1" to `dispatching`.
pub fn cpu_set_dispatch(mode: u8) -> i32 {
    if !access_name("dispatching") {
        errx(
            1,
            "This system does not support setting the dispatching mode of CPUs",
        );
    }
    if mode == 0 {
        if write_string("dispatching", "0").is_err() {
            err_errno(1, "Failed to set horizontal dispatch mode", errno_now());
        }
        out_line("Successfully set horizontal dispatching mode".to_string());
    } else {
        if write_string("dispatching", "1").is_err() {
            err_errno(1, "Failed to set vertical dispatching mode", errno_now());
        }
        out_line("Successfully set vertical dispatching mode".to_string());
    }
    0
}

/// `cpu_configure(sys, cpu_set, setsize, configure)`.
pub fn cpu_configure(cpu_set: &CpuSet, maxcpus: usize, configure: bool) -> i32 {
    let mut fails = 0i64;
    let mut current = 0i32; // C: uninitialized; stale across iterations

    for cpu in 0..maxcpus {
        if !cpu_set.isset(cpu) {
            continue;
        }
        if !access_name(&format!("cpu{cpu}")) {
            warnx(&format!("CPU {cpu} does not exist"));
            fails += 1;
            continue;
        }
        if !access_name(&format!("cpu{cpu}/configure")) {
            warnx(&format!("CPU {cpu} is not configurable"));
            fails += 1;
            continue;
        }
        if let Some(v) = read_s32(&format!("cpu{cpu}/configure")) {
            current = v;
        }
        if current == 1 && configure {
            out_line(format!("CPU {cpu} is already configured"));
            continue;
        }
        if current == 0 && !configure {
            out_line(format!("CPU {cpu} is already deconfigured"));
            continue;
        }
        // onlinecpus == NULL: enabled-CPU deconfigure guard is dead code.
        let (val, verb) = if configure {
            ("1", "configure")
        } else {
            ("0", "deconfigure")
        };
        match write_string(&format!("cpu{cpu}/configure"), val) {
            Err(e) => {
                warn_errno(&format!("CPU {cpu} {verb} failed"), e);
                fails += 1;
            }
            Ok(()) => out_line(format!("CPU {cpu} {verb}d")),
        }
    }

    if fails == 0 {
        0
    } else if fails == maxcpus as i64 {
        -1
    } else {
        1
    }
}
