use clap::Parser;
use colored::ColoredString;
use colored::Colorize;
use std::{
    fmt::Write as _,
    fs::{self, Metadata},
    io::{self, BufWriter, Write},
    os::unix::fs::PermissionsExt,
    path::PathBuf,
};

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

/// Current directory plus shared CLI settings for one step of the walk.
struct TreeOpts<'a> {
    path: String,
    args: &'a Args,
}

struct Directory {
    name: String,
    path: String,
    size: Option<u64>,
}

struct File {
    name: String,
    size: Option<u64>,
    is_executable: bool,
    is_symlink: bool,
}

struct EntryCounts {
    files: usize,
    dirs: usize,
}

pub fn build_tree(args: Args) {
    let opts = TreeOpts {
        path: args.path.clone(),
        args: &args,
    };

    if !dir_exists(&opts) {
        eprintln!("Directory not found: {}", opts.path);
        return;
    }

    let stdout = io::stdout().lock();
    let mut writer = BufWriter::new(stdout);
    let counts = walk(&opts, 0, Vec::new(), &mut writer);
    let _ = writeln!(
        writer,
        "{} directories, {} files",
        counts.dirs, counts.files
    );
    let _ = writer.flush();
}

fn walk(
    opts: &TreeOpts<'_>,
    depth: usize,
    mut gutter: Vec<i32>,
    writer: &mut BufWriter<io::StdoutLock<'_>>,
) -> EntryCounts {
    let mut buf = String::new();
    let (files, dirs) = read_children(opts);
    print_files(&files, dirs.is_empty(), depth, &gutter, &mut buf);
    flush_buf(writer, &mut buf);
    let nested = print_dirs(&dirs, depth, &mut gutter, opts, writer, &mut buf);
    EntryCounts {
        files: files.len() + nested.files,
        dirs: dirs.len() + nested.dirs,
    }
}

fn read_children(opts: &TreeOpts<'_>) -> (Vec<File>, Vec<Directory>) {
    let args = opts.args;
    let mut files = Vec::new();
    let mut dirs = Vec::new();

    let read_dir = match fs::read_dir(&opts.path) {
        Ok(read_dir) => read_dir,
        Err(_) => return (files, dirs),
    };

    for entry in read_dir {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => continue,
        };
        let metadata = match entry.metadata() {
            Ok(metadata) => metadata,
            Err(_) => continue,
        };
        let is_dir = metadata.is_dir();

        // needs to be here so "." doesn't skip on full_paths
        if !args.all && entry.file_name().into_string().unwrap().starts_with('.') {
            continue;
        }

        let mut name = if args.full_paths {
            entry.path().into_string().unwrap()
        } else {
            entry.file_name().into_string().unwrap()
        };

        let size = if args.file_sizes {
            Some(metadata.len())
        } else {
            None
        };

        if is_dir {
            dirs.push(Directory {
                name,
                path: entry.path().into_string().unwrap(),
                size,
            });
        } else if !args.directories {
            let is_symlink = metadata.file_type().is_symlink();
            if is_symlink {
                name = to_symlink(&name, &entry.path());
            }
            files.push(File {
                name,
                size,
                is_executable: is_executable(&metadata),
                is_symlink,
            });
        }
    }

    files.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    dirs.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    (files, dirs)
}

fn print_files(
    files: &Vec<File>,
    no_dirs: bool,
    depth: usize,
    gutter: &Vec<i32>,
    buf: &mut String,
) {
    for (index, file) in files.iter().enumerate() {
        let is_last = index + 1 == files.len() && no_dirs;
        print_line(
            depth,
            &file.name,
            branch(is_last),
            gutter,
            false,
            file.is_executable,
            file.is_symlink,
            file.size,
            buf,
        );
    }
}

fn flush_buf(writer: &mut BufWriter<io::StdoutLock<'_>>, buf: &mut String) {
    if buf.is_empty() {
        return;
    }
    let _ = writer.write_all(buf.as_bytes());
    let _ = writer.flush();
    buf.clear();
}

fn should_descend(opts: &TreeOpts<'_>, depth: usize) -> bool {
    opts.args.limit.is_none_or(|limit| limit > depth + 1)
}

fn print_dirs(
    dirs: &Vec<Directory>,
    depth: usize,
    mut gutter: &mut Vec<i32>,
    opts: &TreeOpts,
    writer: &mut BufWriter<io::StdoutLock<'_>>,
    buf: &mut String,
) -> EntryCounts {
    let mut nested = EntryCounts { files: 0, dirs: 0 };
    for (index, dir) in dirs.iter().enumerate() {
        let is_last = index + 1 == dirs.len();
        print_line(
            depth,
            &dir.name,
            branch(is_last),
            &gutter,
            true,
            false,
            false,
            dir.size,
            buf,
        );
        flush_buf(writer, buf);
        record_gutter(&mut gutter, depth, is_last);

        if should_descend(opts, depth) {
            let child_opts = TreeOpts {
                path: dir.path.clone(),
                args: opts.args,
            };
            let child = walk(&child_opts, depth + 1, gutter.clone(), writer);
            nested.files += child.files;
            nested.dirs += child.dirs;
        }
    }
    nested
}

fn branch(is_last: bool) -> &'static str {
    if is_last { "└──" } else { "├──" }
}

fn record_gutter(gutter: &mut Vec<i32>, depth: usize, is_last: bool) {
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

fn print_line(
    depth: usize,
    filename: &str,
    symbol: &str,
    gutter: &[i32],
    is_dir: bool,
    is_executable: bool,
    is_symlink: bool,
    size: Option<u64>,
    buf: &mut String,
) {
    let mut prefix = String::new();
    for i in 0..depth {
        if gutter.len() > i && gutter[i] == 1 {
            prefix.push_str("│   ");
        } else {
            prefix.push_str("    ");
        }
    }
    let name = if is_dir {
        filename.blue().bold()
    } else if is_symlink {
        // symlink BEFORE executable (symlinks can be executable)
        color_symlink(filename)
    } else if is_executable {
        filename.green().bold()
    } else {
        filename.white().bold()
    };

    let size_str = match size {
        Some(n) => format!(" [{}] ", make_human_readable(n)),
        None => String::new(),
    };

    let _ = writeln!(buf, "{prefix}{symbol}{size_str}{name}");
}

fn make_human_readable(size: u64) -> String {
    if size < 1024 {
        return format!("{size}");
    }
    if size < 1024 * 1024 {
        return format!("{} KB", size / 1024);
    }
    if size < 1024 * 1024 * 1024 {
        return format!("{} MB", size / 1024 / 1024);
    }
    format!("{} GB", size / 1024 / 1024 / 1024)
}

fn dir_exists(opts: &TreeOpts<'_>) -> bool {
    fs::metadata(&opts.path).is_ok_and(|metadata| metadata.is_dir())
}

fn is_executable(metadata: &Metadata) -> bool {
    return metadata.permissions().mode() & 0o111 != 0;
}

fn color_symlink(filename: &str) -> ColoredString {
    let Some((left, right)) = filename.split_once(" -> ") else {
        return filename.cyan().bold();
    };
    let string = format!(
        "{} {} {}",
        left.cyan().bold(),
        "->".white().bold(),
        right.blue().bold()
    );
    ColoredString::from(string)
}

fn to_symlink(name: &str, path: &PathBuf) -> String {
    format!(
        "{} -> {}",
        name,
        fs::read_link(path).unwrap().to_string_lossy()
    )
}
