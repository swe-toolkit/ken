//! RT-CONSOLE-WRITE-LOST-UNFINISHED-LINE: a tool that loses its output says so with its
//! exit code, also when the output ends in no newline.
//!
//! The rule itself is tested in `rt_console_write_lost_unfinished_line.rs`. The tools
//! import catalog modules that CI's language lane does not have, so this file has a name
//! of the catalog lane.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::Mutex;

/// One tool of `examples/`.
#[derive(Clone, Copy)]
struct Tool {
    source: &'static str,
    /// Arguments for an output that ends in a newline.
    line: &'static [&'static str],
    /// Arguments for one that does not.
    piece: &'static [&'static str],
    /// The exit code after a lost output.
    code: i32,
    /// What it then says on standard error. A tool that says nothing is held to that too:
    /// a program that `ken run` refuses to check has a text.
    said: &'static str,
}

const LINE: &[&str] = &["line"];
const PIECE: &[&str] = &["piece"];

const fn tool(
    source: &'static str,
    line: &'static [&'static str],
    piece: &'static [&'static str],
    code: i32,
    said: &'static str,
) -> Tool {
    Tool {
        source,
        line,
        piece,
        code,
        said,
    }
}

const TOOLS: [Tool; 10] = [
    tool(
        "examples/cat/cat.ken.md",
        LINE,
        PIECE,
        1,
        "cat: write error: No space left on device\n",
    ),
    tool(
        "examples/head/head.ken.md",
        LINE,
        PIECE,
        1,
        "head: write error: No space left on device\n",
    ),
    tool(
        "examples/tail/tail.ken.md",
        LINE,
        PIECE,
        1,
        "tail: write error: No space left on device\n",
    ),
    tool("examples/tac/tac.ken", LINE, PIECE, 3, ""),
    tool(
        "examples/expand/expand.ken.md",
        LINE,
        PIECE,
        1,
        "expand: write error: No space left on device\n",
    ),
    tool(
        "examples/unexpand/unexpand.ken.md",
        LINE,
        PIECE,
        1,
        "unexpand: write error: No space left on device\n",
    ),
    tool(
        "examples/basename/basename.ken.md",
        &["x"],
        &["-z", "x"],
        1,
        "basename: write error: No space left on device\n",
    ),
    tool(
        "examples/dirname/dirname.ken.md",
        &["x"],
        &["-z", "x"],
        1,
        "dirname: write error: No space left on device\n",
    ),
    tool(
        "examples/base64/base64.ken.md",
        LINE,
        &["-w0", "line"],
        1,
        "base64: write error: No space left on device\n",
    ),
    tool(
        "examples/base32/base32.ken.md",
        LINE,
        &["-w0", "line"],
        1,
        "base32: write error: No space left on device\n",
    ),
];

fn into_full(tool: &str, arguments: &[&str], directory: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join(tool),
        )
        .arg("--")
        .args(arguments)
        .current_dir(directory)
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null())
        .stdout(File::options().write(true).open("/dev/full").unwrap())
        .output()
        .unwrap()
}

/// Promise class: normative compatibility vector for the texts, durable invariant for the
/// rest. SOURCE: `spec/30-surface/36-effects.md` section 2.1.
///
/// MEASURED: under `ken run`, each tool's exit code and standard error for an output that
/// ends in a newline and for one that does not, both into `/dev/full`. CLAIMED: a tool ends
/// the same way whichever it loses, never with exit 0, and because of the lost write: a
/// tool that is refused, as for a missing module, ends in another way. THE GAP: one of
/// the tools says nothing, so only its exit code tells of the loss; other tools that can
/// end their output without a newline have no row.
#[test]
fn a_tool_that_loses_an_unfinished_line_fails_as_with_a_finished_one() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("line"), "x\n").unwrap();
    std::fs::write(directory.path().join("piece"), "x").unwrap();
    let left = Mutex::new(TOOLS.to_vec());
    let wrong = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| loop {
                let Some(tool) = left.lock().unwrap().pop() else {
                    return;
                };
                assert_ne!(tool.code, 0, "{}: a lost output is a failure", tool.source);
                for arguments in [tool.line, tool.piece] {
                    let output = into_full(tool.source, arguments, directory.path());
                    let said = String::from_utf8_lossy(&output.stderr).into_owned();
                    if (output.status.code(), said.as_str()) != (Some(tool.code), tool.said) {
                        let code = output.status.code();
                        let row = format!("{} {arguments:?}: {code:?}, {said:?}", tool.source);
                        wrong.lock().unwrap().push(row);
                    }
                }
            });
        }
    });
    let wrong = wrong.into_inner().unwrap();
    assert!(wrong.is_empty(), "{wrong:#?}");
}
