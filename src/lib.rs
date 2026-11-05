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
    pub show_hidden: bool,
}

pub fn build_tree(args: Args) {
    _build_tree(&args.path, &args, 0, Vec::new());
}

fn _build_tree(path: &String, args: &Args, depth: usize, mut gutter_columns: Vec<i32>) {
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    let mut dir_paths = Vec::new();

    for entry in fs::read_dir(path).unwrap() {
        let entry = entry.unwrap();

        let is_dir = entry.metadata().unwrap().is_dir();
        let filename = entry.file_name().into_string().unwrap();

        if !args.show_hidden && filename.starts_with(".") {
            continue;
        }

        let child_path = entry.path().into_string().unwrap();
        if is_dir {
            dirs.push(filename);
            dir_paths.push(child_path);
        } else {
            files.push(filename);
        }
    }

    dirs.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()));
    files.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()));

    process_files(FileInfo {
        files: &files,
        dirs_is_empty: dirs.is_empty(),
        depth,
        gutter_columns: &gutter_columns,
    });
    process_dirs(DirInfo {
        args,
        dirs: &dirs,
        depth,
        gutter_columns: &mut gutter_columns,
        dir_paths: &dir_paths,
    });
}

struct FileInfo<'a> {
    files: &'a Vec<String>,
    dirs_is_empty: bool,
    depth: usize,
    gutter_columns: &'a Vec<i32>,
}

fn process_files(file_info: FileInfo) {
    for (index, filename) in file_info.files.iter().enumerate() {
        let symbol = if index + 1 == file_info.files.len() && file_info.dirs_is_empty {
            "└──"
        } else {
            "├──"
        };
        print_line(
            file_info.depth,
            filename,
            symbol,
            &file_info.gutter_columns,
            false,
        );
    }
}

struct DirInfo<'a> {
    args: &'a Args,
    dirs: &'a Vec<String>,
    depth: usize,
    gutter_columns: &'a mut Vec<i32>,
    dir_paths: &'a Vec<String>,
}

fn process_dirs(dir_info: DirInfo) {
    for (index, filename) in dir_info.dirs.iter().enumerate() {
        let symbol = if index + 1 == dir_info.dirs.len() {
            "└──"
        } else {
            "├──"
        };
        print_line(
            dir_info.depth,
            filename,
            symbol,
            &dir_info.gutter_columns,
            true,
        );
        if symbol == "├──" {
            dir_info.gutter_columns.push(1);
        } else if !dir_info.gutter_columns.is_empty()
            && dir_info.gutter_columns.len() > dir_info.depth
        {
            // zero if already exists
            if dir_info.gutter_columns[dir_info.depth] == 1 {
                dir_info.gutter_columns[dir_info.depth] = 0;
            }
        } else {
            // push if it doesn't exist
            dir_info.gutter_columns.push(0);
        }
        if dir_info.args.limit.is_none_or(|l| l > dir_info.depth + 1) {
            _build_tree(
                &dir_info.dir_paths[index],
                dir_info.args,
                dir_info.depth + 1,
                dir_info.gutter_columns.clone(),
            );
        }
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
