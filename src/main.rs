use clap::Parser;
use colored::Colorize;
use dev_tree2::Args;
use dev_tree2::build_tree;

fn main() {
    let args = Args::parse();

    if args.limit.is_some_and(|l| l <= 0) {
        eprintln!("{}: limit must be greater than 0", "Error".red());
        return;
    }
    println!("{}", args.path.blue().bold());
    build_tree(args);
}
