use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=icon.ico");
    println!("cargo:rerun-if-changed=app.rc");
    let res = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("app.res");
    if Command::new("rc.exe")
        .args(["/nologo", "/fo"])
        .arg(&res)
        .arg("app.rc")
        .status()
        .is_ok_and(|x| x.success())
    {
        println!("cargo:rustc-link-arg-bins={}", res.display());
    } else {
        println!("cargo:warning=rc.exe unavailable, using default executable icon");
    }
}
