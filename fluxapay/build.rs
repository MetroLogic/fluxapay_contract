use std::env;

fn main() {
    println!("cargo:rerun-if-env-changed=CARGO_CFG_TARGET_ARCH");
    println!("cargo:rerun-if-changed=Cargo.toml");

    if env::var("CARGO_CFG_TARGET_ARCH").ok().as_deref() != Some("wasm32") {
        return;
    }

    let mut selected: Vec<String> = env::vars_os()
        .filter_map(|(name, _)| {
            let name = name.to_string_lossy();
            name.strip_prefix("CARGO_FEATURE_CONTRACT_")
                .map(|feature| {
                    format!("contract-{}", feature.to_ascii_lowercase().replace('_', "-"))
                })
        })
        .collect();
    selected.sort();

    if selected.len() != 1 {
        let names = if selected.is_empty() {
            "(none)".to_string()
        } else {
            selected.join(", ")
        };
        panic!(
            "WASM builds require exactly one contract-* feature; selected {}: {}",
            selected.len(),
            names
        );
    }
}
