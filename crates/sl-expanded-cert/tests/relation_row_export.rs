// Historical explicit export referee, not a production source-acquisition prerequisite.
use std::io::Write;
use std::process::{Command, Stdio};

fn run(export: bool) -> std::process::Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_sensiblaw-expanded-cert"));
    if export { cmd.arg("--export-relations"); }
    let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped())
        .stderr(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(
        b"C\tparity=1\nD\t7\nS\t3\nT\t0\t0\t2\t0\tby\tby\tADP\tIN\tprep\nE\n"
    ).unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn explicit_export_preserves_source_coordinates_and_default_is_silent() {
    let baseline = run(false);
    assert!(baseline.status.success(), "{:?}", baseline.stderr);
    assert!(baseline.stdout.is_empty());
    let export = run(true);
    assert!(export.status.success(), "{:?}", export.stderr);
    assert_eq!(String::from_utf8(export.stdout).unwrap(),
        "R\t7\t3\t0\t0\t2\tpreposition\troot\ttrue\ttrue\n");
}
