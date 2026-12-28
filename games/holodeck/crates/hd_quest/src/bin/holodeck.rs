//! Holodeck in a headset on Linux: `holodeck [key=value ...] [assets=<dir>]`
//! (`hd_quest::linux_main`; README, *On Linux*).

#[cfg(target_os = "linux")]
fn main() {
    std::process::exit(hd_quest::linux_main(std::env::args().skip(1)));
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("holodeck is the Linux program; on Android the game is the APK (quest.sh)");
}
