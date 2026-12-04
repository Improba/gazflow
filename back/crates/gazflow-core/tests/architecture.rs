//! Guard the computational library, including grouped Rust imports and renamed dependencies.
use proc_macro2::{Delimiter, TokenStream, TokenTree};
use std::path::Path;
use std::process::Command;

fn check_tokens(stream: TokenStream) -> Result<(), String> {
    let tokens: Vec<_> = stream.into_iter().collect();
    for (i, token) in tokens.iter().enumerate() {
        match token {
            TokenTree::Group(g) => check_tokens(g.stream())?,
            TokenTree::Ident(name) if name == "tokio" || name == "axum" => {
                return Err(name.to_string());
            }
            TokenTree::Ident(name) if name == "std" => {
                let next = tokens.get(i + 3);
                let double_colon = matches!((tokens.get(i+1),tokens.get(i+2)), (Some(TokenTree::Punct(a)),Some(TokenTree::Punct(b))) if a.as_char() == ':' && b.as_char() == ':');
                if !double_colon {
                    return Err("unrestricted std import".into());
                }
                match next {
                    Some(TokenTree::Ident(part)) if part != "fs" && part != "env" => {}
                    Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Brace => {
                        for t in g.stream() {
                            match t {
                                TokenTree::Ident(v) if v == "fs" || v == "env" || v == "self" => {
                                    return Err(format!("std::{v}"));
                                }
                                TokenTree::Punct(p) if p.as_char() == '*' => {
                                    return Err("std::*".into());
                                }
                                _ => {}
                            }
                        }
                    }
                    _ => return Err("std filesystem, environment or wildcard import".into()),
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn inspect_sources(dir: &Path) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            inspect_sources(&path);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            let code = std::fs::read_to_string(&path).unwrap();
            let tokens = code.parse::<TokenStream>().unwrap();
            if let Err(violation) = check_tokens(tokens) {
                panic!("{}: {violation}", path.display());
            }
        }
    }
}

#[test]
fn core_has_no_runtime_environment_filesystem_or_web_framework() {
    // Cargo sets the test working directory to the package root.
    inspect_sources(Path::new("src"));
    let tree = Command::new(env!("CARGO"))
        .args([
            "tree",
            "--offline",
            "--locked",
            "-p",
            "gazflow-core",
            "--edges",
            "normal",
            "--prefix",
            "none",
            "--format",
            "{p}",
        ])
        .output()
        .unwrap();
    assert!(
        tree.status.success(),
        "{}",
        String::from_utf8_lossy(&tree.stderr)
    );
    for pkg in String::from_utf8(tree.stdout).unwrap().lines() {
        assert!(
            !matches!(pkg.split_whitespace().next(), Some("axum" | "tokio")),
            "{pkg}"
        );
    }
}

#[test]
fn guard_recognizes_grouped_imports_aliases_and_qualified_paths() {
    for code in [
        "use std::fs as disk;",
        "use std::{fmt, env as system};",
        "use std as runtime;",
        "use std::*;",
        "let _ = ::std::env::vars();",
        "use tokio as executor;",
    ] {
        assert!(check_tokens(code.parse().unwrap()).is_err(), "{code}");
    }
    assert!(check_tokens("use std::{fmt, collections::HashMap};".parse().unwrap()).is_ok());
}
