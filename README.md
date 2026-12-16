# dev-tree2

`dev-tree2` is a small Unix `tree` clone I built to practice Rust after reading [The Rust Programming Language](https://doc.rust-lang.org/book/), applying what I learned to a practical command-line program. It sorts entries by name, uses color to distinguish directories, executables, and symbolic links, and reports the number of files and directories shown.

## Build

You need Rust and Cargo installed. Build the project with:

```sh
cargo build --release
```

The executable will be at `target/release/dev-tree2`.

## Usage

```sh
cargo run -- [OPTIONS] [PATH]
```

If `PATH` is omitted, the current directory is used. For example:

```sh
cargo run -- .
cargo run -- -a -L 2 ~/projects
cargo run -- --file-sizes --full-paths /usr/local/bin
```

Options:

| Option | Description |
| --- | --- |
| `-L`, `--limit <LIMIT>` | Limit the depth of the tree. |
| `-a`, `--all` | Include hidden entries. |
| `-d`, `--directories` | Show directories only. |
| `-f`, `--full-paths` | Show full paths for entries. |
| `-s`, `--file-sizes` | Show entry sizes in bytes or rounded-down KB, MB, or GB. |
| `-h`, `--help` | Print help. |
| `-V`, `--version` | Print version. |
