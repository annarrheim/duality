use std::process::Command;

fn main() {
    glib_build_tools::compile_resources(
        &["data/resources"],
        "data/resources/resources.gresource.xml",
        "duality.gresource",
    );

    // Compile the schema so debug builds can find it without installing it.
    let out_dir = std::env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    let status = Command::new("glib-compile-schemas")
        .arg("--strict")
        .arg(format!("--targetdir={out_dir}"))
        .arg("data")
        .status()
        .expect("couldn't run glib-compile-schemas (install libglib2.0-bin)");
    assert!(status.success(), "glib-compile-schemas failed");
    println!("cargo:rustc-env=DUALITY_SCHEMA_DIR={out_dir}");
    println!("cargo:rerun-if-changed=data/io.github.annarrheim.Duality.gschema.xml");
}
