//! Windows only. The app icon in the executable (Explorer, the taskbar, Alt-Tab): a resource script compiled with
//! MinGW's windres and linked in. Other targets take the icon from their bundle (macOS) or the window (Linux).
//!
//! And opengl32.dll as a delay-loaded import (issue 49): glutin imports WGL statically, and Windows resolves a static
//! import from the executable's own folder before System32, so a Mesa opengl32.dll left beside Chestnut's .exe (often in
//! Downloads) replaced the graphics driver for the window and every device. Delay-loaded, nothing loads it before
//! `main` pins Windows' own (`main::pin_system_opengl`); later loads by name, the engine's included, get that one.
use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets/icon/lighttouch.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let icon = manifest.join("assets/icon/lighttouch.ico");
    let script = out.join("lighttouch.rc");
    std::fs::write(&script, format!("1 ICON \"{}\"\n", icon.display().to_string().replace('\\', "/"))).unwrap();
    let object = out.join("lighttouch-icon.o");
    let windres = env::var("WINDRES").unwrap_or_else(|_| "x86_64-w64-mingw32-windres".into());
    match Command::new(&windres).arg(&script).arg("-O").arg("coff").arg("-o").arg(&object).status() {
        Ok(status) if status.success() => println!("cargo:rustc-link-arg-bins={}", object.display()),
        result => println!("cargo:warning=no icon in the executable: {windres} failed ({result:?})"),
    }
    delay_load_opengl(&out);
}

/// A delay-import `libopengl32.a` in OUT_DIR, found before MinGW's own by `-lopengl32` (glutin's WGL bindings). The
/// helper it calls, `__delayLoadHelper2`, is MinGW's (libmingwex). A build without it would bring the bug back
/// unnoticed, so a failure stops the build.
fn delay_load_opengl(out: &std::path::Path) {
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/DELAYLOAD:opengl32.dll");
        println!("cargo:rustc-link-lib=delayimp");
        return;
    }
    // WGL 1.0, everything glutin's static bindings can reference; a symbol missing here fails the link loudly.
    const EXPORTS: &[&str] = &[
        "wglCopyContext",
        "wglCreateContext",
        "wglCreateLayerContext",
        "wglDeleteContext",
        "wglDescribeLayerPlane",
        "wglGetCurrentContext",
        "wglGetCurrentDC",
        "wglGetLayerPaletteEntries",
        "wglGetProcAddress",
        "wglMakeCurrent",
        "wglRealizeLayerPalette",
        "wglSetLayerPaletteEntries",
        "wglShareLists",
        "wglSwapLayerBuffers",
        "wglUseFontBitmapsA",
        "wglUseFontBitmapsW",
        "wglUseFontOutlinesA",
        "wglUseFontOutlinesW",
    ];
    let def = out.join("opengl32.def");
    std::fs::write(&def, format!("LIBRARY opengl32.dll\nEXPORTS\n{}\n", EXPORTS.join("\n"))).unwrap();
    let lib = out.join("libopengl32.a");
    let dlltool = env::var("DLLTOOL").unwrap_or_else(|_| "x86_64-w64-mingw32-dlltool".into());
    let status = Command::new(&dlltool)
        .arg("--input-def")
        .arg(&def)
        .arg("--output-delaylib")
        .arg(&lib)
        .arg("--dllname")
        .arg("opengl32.dll")
        .status();
    match status {
        Ok(status) if status.success() => println!("cargo:rustc-link-search=native={}", out.display()),
        result => panic!("{dlltool} couldn't make the delay-loaded opengl32 import library ({result:?})"),
    }
}
