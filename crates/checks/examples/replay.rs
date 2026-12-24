//! Trusted local T13 replay. No caller-supplied paths or executable arguments.
use branchraft_checks::{evaluate, source};
use std::fs;
fn main() -> std::io::Result<()> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 3
        || !args
            .iter()
            .all(|v| matches!(v.as_str(), "before" | "after" | "pending"))
        || args[0] == "pending"
        || args[1] == "pending"
    {
        eprintln!(
            "Expected cart variant, quote variant and approved rule. Use before or after. The rule may be pending."
        );
        std::process::exit(2);
    }
    let root = tempfile::tempdir()?;
    fs::create_dir(root.path().join("src"))?;
    for (surface, variant) in [("cart", &args[0]), ("quote", &args[1])] {
        fs::write(
            root.path().join(format!("src/{surface}.ts")),
            source(surface, variant).expect("checked variant"),
        )?;
    }
    let ids = [
        "cart-unit",
        "quote-unit",
        "shipping-parity",
        "shipping-policy",
    ]
    .map(str::to_owned);
    let policy = (args[2] != "pending").then_some(args[2].as_str());
    let result = evaluate(root.path(), &ids, policy);
    println!("{}", serde_json::to_string_pretty(&result)?);
    if result.probe.is_none() {
        std::process::exit(1);
    }
    Ok(())
}
