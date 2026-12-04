//! Every symbol the editor knows is a command TeX knows, with the packages
//! the table names for it. Needs TeX:
//! `cargo test -p miktexit-render --test symbols -- --ignored --nocapture`

use miktexit_core::symbols;
use miktexit_render::{render, Options};

#[test]
#[ignore = "needs MiKTeX"]
fn every_symbol_typesets() {
    // Text commands, and delimiters that TeX takes only after \left.
    let skip = |name: &str| name.starts_with("text") || matches!(name, "lgroup" | "rgroup" | "arrowvert" | "Arrowvert");
    // A package that is not installed says nothing about the table.
    let mut installed = std::collections::HashMap::new();
    let mut has = |package: &'static str| {
        *installed.entry(package).or_insert_with(|| {
            let found = std::process::Command::new("kpsewhich").arg(format!("{package}.sty")).output();
            let there = found.is_ok_and(|o| !o.stdout.is_empty());
            if !there {
                println!("{package} is not installed: its symbols are not tried");
            }
            there
        })
    };
    let names: Vec<&str> = symbols::all()
        .filter(|s| !skip(s.name) && s.package.is_none_or(|p| p == "mathcircumflex" || has(p)))
        .map(|s| s.name)
        .collect();
    // `\not` needs something to strike out.
    let formula = |name: &str| if name == "not" { "$\\not=$".to_string() } else { format!("$\\{name}$") };

    // In lines of a few, so that a failure names few suspects.
    let mut failed = Vec::new();
    for line in names.chunks(12) {
        let text = line.iter().map(|n| formula(n)).collect::<Vec<_>>().join(" ");
        if let Err(e) = render(&text, &Options::default()) {
            failed.push(format!("{}\n{e}", line.join(" ")));
        }
    }
    println!("{} symbols", names.len());
    assert!(failed.is_empty(), "TeX rejects:\n{}", failed.join("\n"));
}
