use clap::Parser;
use colored::Colorize;
use std::fs;

/// my desc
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

struct Directory {
    name: String,
    path: String,
    size: Option<u64>,
}

struct File {
    name: String,
    size: Option<u64>,
}

struct EntryCounts {
    files: usize,
    dirs: usize,
}

pub fn build_tree(args: Args) {
    if !dir_exists(&args.path) {
        eprintln!("Directory not found: {}", args.path);
        return;
    }
    let entry_counts = walk(&args.path, &args, 0, Vec::new());
    println!(
        "{} directories, {} files",
        entry_counts.dirs, entry_counts.files
    );
}

fn dir_exists(path: &str) -> bool {
    fs::metadata(path).is_ok_and(|metadata| metadata.is_dir())
}

fn walk(path: &str, args: &Args, depth: usize, mut gutter_columns: Vec<i32>) -> EntryCounts {
    let (files, dirs) = read_children(
        path,
        args.all,
        args.directories,
        args.full_paths,
        args.file_sizes,
    );
    print_files(&files, dirs.is_empty(), depth, &gutter_columns);

    let nested = print_dirs(&dirs, args, depth, &mut gutter_columns);
    EntryCounts {
        files: files.len() + nested.files,
        dirs: dirs.len() + nested.dirs,
    }
}

fn read_children(
    path: &str,
    all: bool,
    directories: bool,
    full_paths: bool,
    file_sizes: bool,
) -> (Vec<File>, Vec<Directory>) {
    let mut files = Vec::new();
    let mut dirs = Vec::new();

    let read_dir = match fs::read_dir(path) {
        Ok(read_dir) => read_dir,
        Err(_) => return (files, dirs),
    };

    for entry in read_dir {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => continue,
        };
        let is_dir = match entry.metadata() {
            Ok(metadata) => metadata.is_dir(),
            Err(_) => continue,
        };

        // needs to be here so "." doesn't skip on full_paths
        if !all && entry.file_name().into_string().unwrap().starts_with(".") {
            continue;
        }

        let name = if !full_paths {
            entry.file_name().into_string().unwrap()
        } else {
            entry.path().into_string().unwrap()
        };

        let size = if file_sizes {
            match entry.metadata() {
                Ok(metadata) => Some(metadata.len()),
                Err(_) => None,
            }
        } else {
            None
        };

        if is_dir {
            dirs.push(Directory {
                name,
                path: entry.path().into_string().unwrap(),
                size,
            });
        } else if !directories {
            files.push(File { name, size });
        }
    }

    files.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    dirs.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    (files, dirs)
}

fn print_files(files: &Vec<File>, no_dirs: bool, depth: usize, gutter_columns: &[i32]) {
    for (index, file) in files.iter().enumerate() {
        let is_last = index + 1 == files.len() && no_dirs;
        print_line(
            depth,
            &file.name,
            branch(is_last),
            gutter_columns,
            false,
            file.size,
        );
    }
}

fn print_dirs(
    dirs: &[Directory],
    args: &Args,
    depth: usize,
    gutter_columns: &mut Vec<i32>,
) -> EntryCounts {
    let mut entry_counts = EntryCounts { files: 0, dirs: 0 };
    for (index, dir) in dirs.iter().enumerate() {
        let is_last = index + 1 == dirs.len();
        print_line(
            depth,
            &dir.name,
            branch(is_last),
            gutter_columns,
            true,
            dir.size,
        );
        record_gutter(gutter_columns, depth, is_last);

        if args.limit.is_none_or(|limit| limit > depth + 1) {
            let nested = walk(&dir.path, args, depth + 1, gutter_columns.clone());
            entry_counts.files += nested.files;
            entry_counts.dirs += nested.dirs;
        }
    }
    entry_counts
}

fn branch(is_last: bool) -> &'static str {
    if is_last { "└──" } else { "├──" }
}

fn record_gutter(gutter_columns: &mut Vec<i32>, depth: usize, is_last: bool) {
    if !is_last {
        gutter_columns.push(1);
    } else if !gutter_columns.is_empty() && gutter_columns.len() > depth {
        if gutter_columns[depth] == 1 {
            gutter_columns[depth] = 0;
        }
    } else {
        gutter_columns.push(0);
    }
}

fn print_line(
    depth: usize,
    filename: &str,
    symbol: &str,
    gutter_columns: &[i32],
    is_dir: bool,
    size: Option<u64>,
) {
    let mut prefix = String::new();
    for i in 0..depth {
        if gutter_columns.len() > i && gutter_columns[i] == 1 {
            prefix.push_str("│   ");
        } else {
            prefix.push_str("    ");
        }
    }
    let name = if is_dir {
        filename.blue().bold()
    } else {
        filename.white().bold()
    };

    let size_str = if size.is_some() {
        format!(" [{}] ", make_human_readable(size.unwrap()))
    } else {
        String::new()
    };

    println!("{prefix}{symbol}{}{name}", size_str);
}

fn make_human_readable(size: u64) -> String {
    if size < 1024 {
        return format!("{}", size);
    }
    if size < 1024 * 1024 {
        return format!("{} KB", size / 1024);
    }
    if size < 1024 * 1024 * 1024 {
        return format!("{} MB", size / 1024 / 1024);
    }
    format!("{} GB", size / 1024 / 1024 / 1024)
}
