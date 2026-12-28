// Only the Harness checkout contains this build script. Installed projects
// have the CLI sources but no generator templates, examples or vendor inputs.
fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rustc-cfg=harness_checkout");
}
