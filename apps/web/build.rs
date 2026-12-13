use std::{env, fs, io::Read, path::PathBuf};

fn main() {
    const SOURCE: &str = "public-charts.json";
    const MAX_BYTES: u64 = 8 * 1024;
    println!("cargo:rerun-if-changed={SOURCE}");
    let mut bytes = Vec::new();
    fs::File::open(SOURCE)
        .expect("open public chart artifact")
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .expect("read public chart artifact");
    assert!(
        bytes.len() as u64 <= MAX_BYTES,
        "public chart artifact is too large"
    );
    let input = serde_json::from_slice(&bytes).expect("invalid public chart JSON");
    let snapshot = aureka_engine::public_feed::validate_public_visual_artifact(&input)
        .expect("public chart artifact must match the canonical publication projection");
    let output = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output directory"));
    fs::write(output.join(SOURCE), snapshot.to_string()).expect("write public chart projection");
}
