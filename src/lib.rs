use clap::Parser;
use std::cell::RefCell;
use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::io::AsRawFd;
use std::path::{Path, PathBuf};

/// Parsed command-line arguments.
#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
pub struct Args {
    #[arg(default_value = ".")]
    pub path: String,

    /// Limit the depth of the tree
    #[arg(short = 'L', long)]
    pub limit: Option<usize>,

    /// Include hidden files
    #[arg(short = 'a', long)]
    pub all: bool,

    /// Include directories
    #[arg(short = 'd', long)]
    pub directories: bool,

    /// Include full paths
    #[arg(short = 'f', long)]
    pub full_paths: bool,

    /// Include file sizes
    #[arg(short = 's', long)]
    pub file_sizes: bool,
}

struct Ctx<'a> {
    args: &'a Args,
    /// ANSI colors, matching the `colored` crate's tty / CLICOLOR rules.
    color: bool,
}

struct EntryCounts {
    files: usize,
    dirs: usize,
}

enum Dirent {
    Directory {
        name: String,
        path: PathBuf,
        size: Option<u64>,
        has_sticky_bit: bool,
    },
    File {
        name: String,
        size: Option<u64>,
        is_executable: bool,
        is_symlink: bool,
    },
}

impl Dirent {
    fn name(&self) -> &str {
        match self {
            Dirent::Directory { name, .. } | Dirent::File { name, .. } => name,
        }
    }
}

struct Job {
    path: PathBuf,
    depth: usize,
    gutter: Vec<i32>,
}

struct Frame {
    text: Vec<u8>,
    children: Vec<(usize, Frame)>,
    counts: EntryCounts,
}

const DT_UNKNOWN: u8 = 0;
const DT_DIR: u8 = 4;
const DT_LNK: u8 = 10;

pub fn build_tree(args: Args) {
    let path = PathBuf::from(&args.path);
    if !path.is_dir() {
        eprintln!("Directory not found: {}", args.path);
        return;
    }

    let ctx = Ctx {
        args: &args,
        color: colored::control::SHOULD_COLORIZE.should_colorize(),
    };
    let frame = walk(
        Job {
            path,
            depth: 0,
            gutter: Vec::new(),
        },
        &ctx,
    );

    let stdout = io::stdout().lock();
    let mut writer = BufWriter::with_capacity(1 << 20, stdout);
    let _ = write_frame(&mut writer, &frame);
    let _ = writeln!(
        writer,
        "\n{} directories, {} files",
        frame.counts.dirs + 1,
        frame.counts.files
    );
    let _ = writer.flush();
}

fn walk(job: Job, ctx: &Ctx<'_>) -> Frame {
    let dirents = with_dent_buf(|buf| read_children(&job.path, job.depth, ctx, buf));
    let last = dirents.len().saturating_sub(1);
    let mut gutter = job.gutter;
    let mut text = Vec::with_capacity(dirents.len() * 32);
    let mut jobs = Vec::new();
    let mut offsets = Vec::new();
    let mut counts = EntryCounts { files: 0, dirs: 0 };

    for (i, dirent) in dirents.into_iter().enumerate() {
        let is_last = i == last;
        write_line(&mut text, &dirent, job.depth, is_last, &gutter, ctx.color);
        match dirent {
            Dirent::Directory { path, .. } => {
                update_gutter(&mut gutter, job.depth, is_last);
                if no_limit(ctx.args, job.depth) {
                    offsets.push(text.len());
                    jobs.push(Job {
                        path,
                        depth: job.depth + 1,
                        gutter: gutter_snapshot(&gutter, job.depth),
                    });
                }
                counts.dirs += 1;
            }
            Dirent::File { .. } => counts.files += 1,
        }
    }

    let frames = descend(jobs, ctx);
    let mut children = Vec::with_capacity(frames.len());
    for (off, frame) in offsets.into_iter().zip(frames) {
        counts.files += frame.counts.files;
        counts.dirs += frame.counts.dirs;
        children.push((off, frame));
    }

    Frame {
        text,
        children,
        counts,
    }
}

fn descend(jobs: Vec<Job>, ctx: &Ctx<'_>) -> Vec<Frame> {
    if jobs.len() <= 1 {
        return jobs.into_iter().map(|job| walk(job, ctx)).collect();
    }
    let mut jobs = jobs;
    let right = jobs.split_off(jobs.len() / 2);
    let (left, right) = rayon::join(|| descend(jobs, ctx), || descend(right, ctx));
    let mut left = left;
    left.extend(right);
    left
}

fn with_dent_buf<R>(f: impl FnOnce(&mut Vec<u64>) -> R) -> R {
    thread_local! {
        static BUF: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
    }
    BUF.with(|buf| {
        let mut buf = buf.borrow_mut();
        if buf.capacity() < 8192 {
            buf.reserve(8192);
        }
        f(&mut buf)
    })
}

fn read_children(parent: &Path, depth: usize, ctx: &Ctx<'_>, buf: &mut Vec<u64>) -> Vec<Dirent> {
    let Ok(file) = File::open(parent) else {
        return Vec::new();
    };
    let fd = file.as_raw_fd();
    let base = buf.as_mut_ptr() as *mut u8;
    let cap = buf.capacity() * size_of::<u64>();
    let need_meta = ctx.color || ctx.args.file_sizes;
    let recurse = no_limit(ctx.args, depth);
    let mut dirents = Vec::new();

    loop {
        let nread = unsafe {
            libc::syscall(
                libc::SYS_getdents64,
                libc::c_long::from(fd),
                base,
                cap as libc::c_long,
            )
        };
        if nread <= 0 {
            break;
        }
        let nread = nread as isize;

        let mut off = 0isize;
        while off + 19 <= nread {
            let rec = unsafe { base.offset(off) };
            let reclen = unsafe { u16::from_ne_bytes([*rec.add(16), *rec.add(17)]) as isize };
            if reclen < 19 || off + reclen > nread {
                break;
            }
            let dtype = unsafe { *rec.add(18) };
            let name_ptr = unsafe { rec.add(19) };
            let name_len = (reclen - 19) as usize;
            let raw = unsafe { std::slice::from_raw_parts(name_ptr, name_len) };
            let Some(end) = raw.iter().position(|&b| b == 0) else {
                off += reclen;
                continue;
            };
            let name_bytes = &raw[..end];
            if name_bytes == b"." || name_bytes == b".." {
                off += reclen;
                continue;
            }
            if !ctx.args.all && name_bytes.first() == Some(&b'.') {
                off += reclen;
                continue;
            }
            if ctx.args.directories && dtype != DT_DIR && dtype != DT_UNKNOWN {
                off += reclen;
                continue;
            }

            let c_name = name_ptr as *const libc::c_char;
            let meta = if need_meta || dtype == DT_UNKNOWN {
                match lstat_at(fd, c_name) {
                    Some(st) => Some(st),
                    None => {
                        off += reclen;
                        continue;
                    }
                }
            } else {
                None
            };

            let (is_dir, is_symlink) = if dtype == DT_UNKNOWN {
                let Some(st) = meta.as_ref() else {
                    off += reclen;
                    continue;
                };
                let fmt = st.st_mode & libc::S_IFMT;
                (fmt == libc::S_IFDIR, fmt == libc::S_IFLNK)
            } else {
                (dtype == DT_DIR, dtype == DT_LNK)
            };
            if ctx.args.directories && !is_dir {
                off += reclen;
                continue;
            }

            let size = if ctx.args.file_sizes {
                meta.as_ref().map(|st| st.st_size as u64)
            } else {
                None
            };
            let mode = meta.as_ref().map(|st| st.st_mode).unwrap_or(0);

            if is_dir {
                let path = if recurse || ctx.args.full_paths {
                    parent.join(OsStr::from_bytes(name_bytes))
                } else {
                    PathBuf::new()
                };
                let name = if ctx.args.full_paths {
                    path.to_string_lossy().into_owned()
                } else {
                    bytes_to_string(name_bytes)
                };
                dirents.push(Dirent::Directory {
                    name,
                    path,
                    size,
                    has_sticky_bit: mode & libc::S_ISVTX != 0,
                });
            } else {
                let mut name = if ctx.args.full_paths {
                    parent
                        .join(OsStr::from_bytes(name_bytes))
                        .to_string_lossy()
                        .into_owned()
                } else {
                    bytes_to_string(name_bytes)
                };
                if is_symlink {
                    name.push_str(" -> ");
                    name.push_str(&read_link_at(fd, c_name));
                }
                dirents.push(Dirent::File {
                    name,
                    size,
                    is_executable: mode & 0o111 != 0,
                    is_symlink,
                });
            }
            off += reclen;
        }
    }

    dirents.sort_by(|a, b| a.name().cmp(b.name()));
    dirents
}

fn lstat_at(fd: i32, name: *const libc::c_char) -> Option<libc::stat> {
    let mut st = std::mem::MaybeUninit::<libc::stat>::uninit();
    let rc = unsafe { libc::fstatat(fd, name, st.as_mut_ptr(), libc::AT_SYMLINK_NOFOLLOW) };
    if rc == 0 {
        Some(unsafe { st.assume_init() })
    } else {
        None
    }
}

fn read_link_at(fd: i32, name: *const libc::c_char) -> String {
    let mut buf = [0u8; 1024];
    let n = unsafe {
        libc::readlinkat(
            fd,
            name,
            buf.as_mut_ptr() as *mut libc::c_char,
            buf.len(),
        )
    };
    if n < 0 {
        return String::new();
    }
    let n = n as usize;
    if n < buf.len() {
        return bytes_to_string(&buf[..n]);
    }
    let mut heap = vec![0u8; 8192];
    loop {
        let n = unsafe {
            libc::readlinkat(
                fd,
                name,
                heap.as_mut_ptr() as *mut libc::c_char,
                heap.len(),
            )
        };
        if n < 0 {
            return String::new();
        }
        let n = n as usize;
        if n < heap.len() {
            return bytes_to_string(&heap[..n]);
        }
        if heap.len() > 1_048_576 {
            return bytes_to_string(&heap[..n]);
        }
        heap.resize(heap.len() * 2, 0);
    }
}

fn bytes_to_string(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_owned(),
        Err(_) => String::from_utf8_lossy(bytes).into_owned(),
    }
}

fn write_frame(writer: &mut impl Write, frame: &Frame) -> io::Result<()> {
    let mut pos = 0;
    for (off, child) in &frame.children {
        writer.write_all(&frame.text[pos..*off])?;
        write_frame(writer, child)?;
        pos = *off;
    }
    writer.write_all(&frame.text[pos..])
}

fn write_line(
    out: &mut Vec<u8>,
    dirent: &Dirent,
    depth: usize,
    is_last: bool,
    gutter: &[i32],
    color: bool,
) {
    for i in 0..depth {
        if gutter.get(i) == Some(&1) {
            out.extend_from_slice("│   ".as_bytes());
        } else {
            out.extend_from_slice(b"    ");
        }
    }
    if is_last {
        out.extend_from_slice("└──".as_bytes());
    } else {
        out.extend_from_slice("├──".as_bytes());
    }

    match dirent {
        Dirent::Directory {
            name,
            size,
            has_sticky_bit,
            ..
        } => {
            write_size(out, *size);
            if *has_sticky_bit {
                paint(out, b"\x1b[1;42;34m", name, color);
            } else {
                paint(out, b"\x1b[1;34m", name, color);
            }
        }
        Dirent::File {
            name,
            size,
            is_symlink: true,
            ..
        } => {
            write_size(out, *size);
            write_symlink(out, name, color);
        }
        Dirent::File {
            name,
            size,
            is_executable: true,
            ..
        } => {
            write_size(out, *size);
            paint(out, b"\x1b[1;32m", name, color);
        }
        Dirent::File { name, size, .. } => {
            write_size(out, *size);
            paint(out, b"\x1b[37m", name, color);
        }
    }
    out.push(b'\n');
}

fn paint(out: &mut Vec<u8>, code: &[u8], text: &str, color: bool) {
    if color {
        out.extend_from_slice(code);
        out.extend_from_slice(text.as_bytes());
        out.extend_from_slice(b"\x1b[0m");
    } else {
        out.extend_from_slice(text.as_bytes());
    }
}

fn write_symlink(out: &mut Vec<u8>, name: &str, color: bool) {
    if !color {
        out.extend_from_slice(name.as_bytes());
        return;
    }
    let Some((left, right)) = name.split_once(" -> ") else {
        paint(out, b"\x1b[1;36m", name, true);
        return;
    };
    paint(out, b"\x1b[1;36m", left, true);
    out.push(b' ');
    paint(out, b"\x1b[1;37m", "->", true);
    out.push(b' ');
    paint(out, b"\x1b[1;34m", right, true);
}

fn write_size(out: &mut Vec<u8>, size: Option<u64>) {
    let Some(size) = size else {
        return;
    };
    out.push(b' ');
    out.push(b'[');
    if size < 1024 {
        push_u64(out, size);
    } else if size < 1024 * 1024 {
        push_u64(out, size / 1024);
        out.extend_from_slice(b" KB");
    } else if size < 1024 * 1024 * 1024 {
        push_u64(out, size / 1024 / 1024);
        out.extend_from_slice(b" MB");
    } else {
        push_u64(out, size / 1024 / 1024 / 1024);
        out.extend_from_slice(b" GB");
    }
    out.push(b']');
    out.push(b' ');
}

fn push_u64(out: &mut Vec<u8>, mut n: u64) {
    let mut buf = [0u8; 20];
    let mut i = buf.len();
    loop {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    out.extend_from_slice(&buf[i..]);
}

fn update_gutter(gutter: &mut Vec<i32>, depth: usize, is_last: bool) {
    if !is_last {
        gutter.push(1);
    } else if !gutter.is_empty() && gutter.len() > depth {
        if gutter[depth] == 1 {
            gutter[depth] = 0;
        }
    } else {
        gutter.push(0);
    }
}

fn gutter_snapshot(gutter: &[i32], depth: usize) -> Vec<i32> {
    let n = (depth + 1).min(gutter.len());
    gutter[..n].to_vec()
}

fn no_limit(args: &Args, depth: usize) -> bool {
    args.limit.is_none_or(|limit| limit > depth + 1)
}
