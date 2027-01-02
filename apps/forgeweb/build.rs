use std::process::Command;

fn main() {
    println!("cargo:rustc-check-cfg=cfg(shared_memory)");
    let target = std::env::var("TARGET").unwrap();
    if target != "wasm32-wasip1-threads" {
        return;
    }
    println!("cargo:rustc-cfg=shared_memory");
    let result = Command::new(std::env::var_os("RUSTC").unwrap())
        .args(["--print", "target-libdir", "--target", &target])
        .output()
        .unwrap();
    assert!(result.status.success());
    let lib = String::from_utf8(result.stdout).unwrap();
    println!("cargo:rustc-link-arg-cdylib={}/self-contained/crt1-reactor.o", lib.trim());
    println!("cargo:rustc-link-arg-cdylib=--export=_initialize");
    println!("cargo:rustc-link-arg-cdylib=--export=wasi_thread_start");
    println!("cargo:rustc-link-arg-cdylib=--export=__tls_base");
    println!("cargo:rustc-link-arg-cdylib=--max-memory=4294967296");
}
