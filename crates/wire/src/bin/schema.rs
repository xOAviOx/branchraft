use branchraft_wire::Frame;
fn main() {
    let schema = schemars::schema_for!(Frame);
    println!(
        "{}",
        serde_json::to_string_pretty(&schema).expect("wire schema")
    );
}
