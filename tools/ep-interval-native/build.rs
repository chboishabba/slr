// Local opt-in qualification of the original DASHI C/C++ V3 reference.
// No network fetch, CI, or new Fourier implementation. Git blobs, not an
// unverified external archive, are bound before compiling the include graph.
use std::{env,path::PathBuf,process::Command};
const PINS:&[(&str,&str)]=&[
    ("fracdash-impl/native/modular_hyperfabric_dynamic.cpp","e62bef549c698e8d0638667affb02dfba48af7fa"),
    ("fracdash-impl/native/modular_hyperfabric_field.cpp","a78cbf916da002408d5d6f96826e3fcf4901733c"),
    ("fracdash-impl/native/modular_hyperfabric_operations.cpp","822a6f75d265e7aa4bdcf8f9df14a1eae172e3bd"),
    ("fracdash-impl/native/modular_hyperfabric_wire.cpp","0405ce5aef8b52ac76137a5d1a156cced7dc231a"),
    ("scripts/reference/grh_character_crt_exact.c","2574e737dea530523ac579bd47714c5122efac78"),
    ("scripts/reference/grh_pocklington_gmp.c","8abd498a94ebb5787baff4238203b76af8e97488"),
    ("fracdash-impl/native/modular_hyperfabric_convolution_demand.hpp","8c14508f720b9d614c3978edf4f4c637f13caca5"),
    ("fracdash-impl/native/modular_hyperfabric_demand.hpp","3e28f86433648ba8902a96a6c739af1df773db87"),
    ("scripts/reference/grh_character_graph_bridge.c","5188bac47d38617ac8aed147b11e54d24082efee"),
    ("scripts/reference/grh_character_joint_exact.c","a850baa730060f89a188c1b5e69df3bc97577b34"),
    ("scripts/reference/grh_fourier_convolution_exact.c","2f0842f80f0384197ce0e3512630af7ca2821d24"),
    ("scripts/reference/grh_character_dynamic.c","ef13d3cb02685f97729a99bb41037b593c770b20"),
    ("scripts/reference/grh_pocklington_restart.c","9143cb9a7520177ab49f6649d21d112ff7c55676"),
    ("scripts/reference/grh_fourier_coprime_row.h","d0dc7d69a2601d9223a6cecd62f9545054797044"),
    ("scripts/reference/grh_fourier_joint_plan.h","39b290cb2d2a979788c82ed4c2b106ecc72f2c34"),
];
fn run(mut c:Command){
    let status=c.status().expect("local build command unavailable");
    assert!(status.success(),"local V3 build failed: {c:?}");
}
fn main(){
    println!("cargo:rerun-if-env-changed=DASHI_V3_ROOT");
    println!("cargo:rerun-if-env-changed=CARGO_FEATURE_V3_RESIDENT");
    if env::var_os("CARGO_FEATURE_V3_RESIDENT").is_none(){return;}
    assert_eq!(env::var("CARGO_CFG_TARGET_OS").unwrap(),"linux","local Linux V3 qualification only");
    assert_eq!(env::var("CARGO_CFG_TARGET_POINTER_WIDTH").unwrap(),"64","LP64 required");
    assert_eq!(env::var("HOST").unwrap(),env::var("TARGET").unwrap(),"no cross compilation");
    let root=PathBuf::from(env::var_os("DASHI_V3_ROOT").expect("set DASHI_V3_ROOT to pinned DASHI checkout")).canonicalize().unwrap();
    for &(path,sha) in PINS{
        let file=root.join(path);
        println!("cargo:rerun-if-changed={}",file.display());
        let out=Command::new("git").args(["hash-object","--no-filters"]).arg(&file).output().unwrap();
        assert!(out.status.success()&&String::from_utf8(out.stdout).unwrap().trim()==sha,"V3 source pin mismatch: {path}");
    }
    let out=PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let c=out.join("dashi_v3_c.o");let cpp=out.join("dashi_v3_cpp.o");
    let mut cmd=Command::new("timeout");
    cmd.args(["90s","cc","-std=c11","-O2","-fPIC","-Wall","-Wextra","-Wno-unused-function","-c"]).arg(root.join("scripts/reference/grh_character_graph_bridge.c")).arg("-o").arg(&c);
    run(cmd);
    let mut cmd=Command::new("timeout");
    cmd.args(["90s","c++","-std=c++20","-O2","-fPIC","-Wall","-Wextra","-Wno-unused-function","-DDASHI_RESIDENT_ABI","-c"]).arg(root.join("fracdash-impl/native/modular_hyperfabric_dynamic.cpp")).arg("-o").arg(&cpp);
    run(cmd);
    let archive=out.join("libdashi_v3_resident.a");
    let mut cmd=Command::new("ar");cmd.arg("crs").arg(&archive).arg(&cpp).arg(&c);run(cmd);
    println!("cargo:rustc-link-search=native={}",out.display());
    println!("cargo:rustc-link-lib=static=dashi_v3_resident");
    println!("cargo:rustc-link-lib=dylib=stdc++");
    println!("cargo:rustc-link-lib=dylib=gmp");
}
