fn main() {
    let report = splint_bench::run(splint_bench::HELDOUT_SEED, 2000);
    println!(
        "{}",
        serde_json::to_string_pretty(&report).unwrap_or_default()
    );
    if !report.passes_threshold {
        std::process::exit(1);
    }
}
