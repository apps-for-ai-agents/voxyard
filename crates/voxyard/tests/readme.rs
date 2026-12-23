use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn vx(dir: &Path, args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_voxyard")).args(args).current_dir(dir).output().expect("run voxyard");
    let mut t = String::from_utf8_lossy(&out.stdout).to_string();
    t.push_str(&String::from_utf8_lossy(&out.stderr));
    (out.status.code().unwrap_or(-1), t)
}

fn blocks(md: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut lines = md.lines();
    while let Some(l) = lines.next() {
        if let Some(lang) = l.strip_prefix("```") {
            let mut body = String::new();
            for b in lines.by_ref() {
                if b.starts_with("```") {
                    break;
                }
                body.push_str(b);
                body.push('\n');
            }
            out.push((lang.to_string(), body));
        }
    }
    out
}

#[test]
fn readme_shell_block_gives_the_printed_check_and_its_fixes_pass() {
    let md = std::fs::read_to_string(root().join("README.md")).unwrap();
    let bs = blocks(&md);
    let shell = bs.iter().find(|(l, b)| l == "sh" && b.contains("voxyard new w.vxy")).expect("README shell block").1.clone();
    let printed = bs.iter().find(|(l, b)| l.is_empty() && b.starts_with("voxyard check: FAIL")).expect("README check output").1.clone();
    let dir = std::env::temp_dir().join(format!("voxyard-readme-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("demo")).unwrap();
    std::fs::copy(root().join("demo").join("cottage.json"), dir.join("demo").join("cottage.json")).unwrap();
    let mut first_check = None;
    let mut checks = Vec::new();
    for line in shell.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut args = Vec::new();
        let mut rest = line.strip_prefix("voxyard ").expect("every line runs voxyard");
        while !rest.is_empty() {
            rest = rest.trim_start();
            if let Some(r) = rest.strip_prefix('"') {
                let end = r.find('"').unwrap();
                args.push(r[..end].to_string());
                rest = &r[end + 1..];
            } else {
                let end = rest.find(' ').unwrap_or(rest.len());
                args.push(rest[..end].to_string());
                rest = &rest[end..];
            }
        }
        let a: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        let (code, out) = vx(&dir, &a);
        if a[0] == "check" {
            checks.push((a.contains(&"--fix"), code, out.clone()));
            if first_check.is_none() {
                first_check = Some((code, out));
            }
        } else {
            assert_eq!(code, 0, "voxyard {:?}:\n{}", a, out);
        }
    }
    let (code, out) = first_check.expect("the block runs check");
    assert_eq!(code, 1);
    assert_eq!(out, printed, "README check output is stale");
    let (fixed, code, out) = checks.last().unwrap().clone();
    assert!(fixed, "the block ends its checks with --fix");
    assert_eq!(code, 0, "{}", out);
    let (code, out) = vx(&dir, &["check", "w.vxy"]);
    assert_eq!(code, 0, "{}", out);
    assert!(out.starts_with("voxyard check: PASS  0 errors, 0 warnings"), "{}", out);
    assert!(dir.join("house.png").exists());
    let _ = std::fs::remove_dir_all(&dir);
}
