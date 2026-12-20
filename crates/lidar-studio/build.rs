fn main() {
    println!("cargo:rerun-if-changed=../lidar-dataset-runner/icons/icon.ico");
    println!("cargo:rerun-if-env-changed=RC");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let rc = out.join("studio.rc");
    let res = out.join("studio.res");
    std::fs::write(&rc, "1 ICON \"../lidar-dataset-runner/icons/icon.ico\"").unwrap();
    if std::process::Command::new(std::env::var_os("RC").unwrap_or_else(|| "rc.exe".into()))
        .arg("/nologo")
        .arg("/fo")
        .arg(&res)
        .arg(rc)
        .status()
        .is_ok_and(|s| s.success())
    {
        println!("cargo:rustc-link-arg={}", res.display());
    }
}
