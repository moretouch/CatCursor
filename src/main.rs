#![cfg_attr(windows, windows_subsystem = "windows")]
mod cat;
mod coat;
mod focus;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod native;
mod render;
mod rig;
#[cfg(test)]
mod tests;
mod thought;
mod update;
#[cfg(windows)]
mod windows;
mod yarn;

fn main() {
    #[cfg(windows)]
    windows::run_app();
    #[cfg(target_os = "macos")]
    macos::run_app();
    #[cfg(not(any(windows, target_os = "macos")))]
    compile_error!("CatCursor supports Windows and macOS");
}
