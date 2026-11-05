use clap::Parser;
use colored::Colorize;
use std::fs;

/// my desc
#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
pub struct Args {
    #[arg(default_value = ".")]
    pub path: String,

    #[arg(short = 'L', long, default_value = None)]
    pub limit: Option<usize>,

    #[arg(short = 'a', long, default_value = "false")]
    pub all: bool,
}

struct Directory {
    name: String,
    path: String,
}

struct EntryCounts {
    files: usize,
    dirs: usize,
}

impl std::ops::AddAssign for EntryCounts {
    fn add_assign(&mut self, other: Self) {
        self.files += other.files;
        self.dirs += other.dirs;
    }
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
    let (files, dirs) = read_children(path, args.all);
    print_files(&files, dirs.is_empty(), depth, &gutter_columns);

    let mut entry_counts = EntryCounts {
        files: files.len(),
        dirs: dirs.len(),
    };
    entry_counts += print_dirs(&dirs, args, depth, &mut gutter_columns);

    entry_counts
}

fn read_children(path: &str, all: bool) -> (Vec<String>, Vec<Directory>) {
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
        let name = entry.file_name().into_string().unwrap();

        if !all && name.starts_with(".") {
            continue;
        }

        if is_dir {
            dirs.push(Directory {
                name,
                path: entry.path().into_string().unwrap(),
            });
        } else {
            files.push(name);
        }
    }

    files.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()));
    dirs.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    (files, dirs)
}

fn print_files(files: &[String], no_dirs: bool, depth: usize, gutter_columns: &[i32]) {
    for (index, filename) in files.iter().enumerate() {
        let is_last = index + 1 == files.len() && no_dirs;
        print_line(depth, filename, branch(is_last), gutter_columns, false);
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
        print_line(depth, &dir.name, branch(is_last), gutter_columns, true);
        record_gutter(gutter_columns, depth, is_last);

        if args.limit.is_none_or(|limit| limit > depth + 1) {
            entry_counts += walk(&dir.path, args, depth + 1, gutter_columns.clone());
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

fn print_line(depth: usize, filename: &str, symbol: &str, gutter_columns: &[i32], is_dir: bool) {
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
    println!("{prefix}{symbol} {name}");
}
