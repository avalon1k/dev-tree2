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
}

pub fn build_tree(args: Args) {
    _build_tree(&args.path, 0, args.limit, Vec::new());
}

fn _build_tree(path: &String, depth: usize, limit: Option<usize>, mut gutter_columns: Vec<i32>) {
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    let mut dir_paths = Vec::new();

    for entry in fs::read_dir(path).unwrap() {
        let entry = entry.unwrap();

        let is_dir = entry.metadata().unwrap().is_dir();
        let filename = entry.file_name().into_string().unwrap();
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

    process_files(&files, &dirs, depth, &gutter_columns);
    process_dirs(&dirs, depth, limit, &mut gutter_columns, &dir_paths);
}

fn process_files(files: &Vec<String>, dirs: &Vec<String>, depth: usize, gutter_columns: &Vec<i32>) {
    for (index, filename) in files.iter().enumerate() {
        let symbol = if index + 1 == files.len() && dirs.is_empty() {
            "└──"
        } else {
            "├──"
        };
        print_line(depth, filename, symbol, &gutter_columns, false);
    }
}

fn process_dirs(
    dirs: &Vec<String>,
    depth: usize,
    limit: Option<usize>,
    gutter_columns: &mut Vec<i32>,
    dir_paths: &Vec<String>,
) {
    for (index, filename) in dirs.iter().enumerate() {
        let symbol = if index + 1 == dirs.len() {
            "└──"
        } else {
            "├──"
        };
        print_line(depth, filename, symbol, &gutter_columns, true);
        if symbol == "├──" {
            gutter_columns.push(1);
        } else if !gutter_columns.is_empty() && gutter_columns.len() > depth {
            // zero if already exists
            if gutter_columns[depth] == 1 {
                gutter_columns[depth] = 0;
            }
        } else {
            // push if it doesn't exist
            gutter_columns.push(0);
        }
        if limit.is_none_or(|l| l > depth + 1) {
            _build_tree(&dir_paths[index], depth + 1, limit, gutter_columns.clone());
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
