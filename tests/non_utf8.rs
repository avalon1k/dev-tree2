use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::process::Command;

#[test]
fn non_utf8_entries_are_displayed_but_walked_by_their_real_paths() {
    let root = std::env::temp_dir().join(format!("dev-tree2-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let dir = root.join(OsStr::from_bytes(b"dir-\xff"));
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join(OsStr::from_bytes(b"file-\xfe")), b"data").unwrap();
    fs::write(root.join(OsStr::from_bytes(b".hidden-\xfd")), b"").unwrap();

    for flags in [vec![], vec!["--full-paths"], vec!["--all"]] {
        let output = Command::new(env!("CARGO_BIN_EXE_dev-tree2"))
            .current_dir(&root)
            .args(&flags)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let listing = String::from_utf8(output.stdout).unwrap();
        assert!(listing.contains("dir-�"));
        assert!(listing.contains("file-�"));
        assert_eq!(listing.contains(".hidden-�"), flags.contains(&"--all"));
        if flags.contains(&"--full-paths") {
            assert!(listing.contains("./dir-�/file-�"));
        }
    }
    fs::remove_dir_all(root).unwrap();
}
