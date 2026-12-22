use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

struct Folder(PathBuf);

impl Folder {
    fn new(files: &[(&str, &str)]) -> Folder {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("localegap-{}-{number}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        for (name, text) in files {
            let path = root.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        Folder(root)
    }

    fn run(&self, args: &[&str]) -> (i32, String) {
        let output =
            Command::new(env!("CARGO_BIN_EXE_localegap")).current_dir(&self.0).args(args).output().unwrap();
        let text = String::from_utf8_lossy(&output.stdout) + String::from_utf8_lossy(&output.stderr);
        (output.status.code().unwrap(), text.into_owned())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn one_file_per_language() {
    let folder = Folder::new(&[
        ("en.json", r#"{"hi":"Hi {name}","bye":"Bye"}"#),
        ("fr.json", r#"{"hi":"Salut {name}"}"#),
        ("yo.json", r#"{"hi":"Bawo {name}","bye":"O dabo"}"#),
    ]);
    let (code, text) = folder.run(&[]);
    assert_eq!(code, 1);
    assert_eq!(text, "fr  50% translated\n  missing (1):\n    bye\nyo  100% translated\n");
}

#[test]
fn one_folder_per_language() {
    let folder = Folder::new(&[
        ("en/common.json", r#"{"ok":"OK"}"#),
        ("en/shop/cart.json", r#"{"total":"Total"}"#),
        ("ig/common.json", r#"{"ok":"Ọ dị mma"}"#),
        ("utils/index.ts", ""),
    ]);
    let (code, text) = folder.run(&[]);
    assert_eq!(code, 1);
    assert!(text.contains("shop/cart:total") && !text.contains("utils"), "{text}");
}

#[test]
fn extra_keys_only_fail_when_asked() {
    let folder = Folder::new(&[("en.json", r#"{"a":"A"}"#), ("fr.json", r#"{"a":"A","old":"X"}"#)]);
    assert_eq!(folder.run(&[]).0, 0);
    assert_eq!(folder.run(&["--extra"]).0, 1);
    assert!(folder.run(&["--base", "fr"]).1.contains("old"));
}

#[test]
fn bad_input_is_an_error() {
    let folder = Folder::new(&[("en.json", "{}"), ("fr.json", "{oops")]);
    let (code, text) = folder.run(&[]);
    assert!(code == 2 && text.contains("fr.json is not valid JSON"), "{text}");
    assert_eq!(folder.run(&["--base", "de"]).0, 2);
    assert_eq!(folder.run(&["--nope"]).0, 2);
    assert_eq!(Folder::new(&[("en.json", "{}")]).run(&[]).0, 2);
}

#[test]
fn one_language_can_be_checked_alone() {
    let folder = Folder::new(&[("en.json", r#"{"a":"A"}"#), ("fr.json", r#"{"a":"B"}"#), ("de.json", "{}")]);
    assert_eq!(folder.run(&[]).0, 1);
    assert_eq!(folder.run(&["--only", "fr"]), (0, "fr  100% translated\n".into()));
    assert_eq!(folder.run(&["--only", "xx"]).0, 2);
}
