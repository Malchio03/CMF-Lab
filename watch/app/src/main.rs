//! Entry point only; the app is in the library, where host tests can reach it.
#![cfg_attr(any(target_os = "none", wp2_sim), no_std, no_main)]

#[cfg(any(target_os = "none", wp2_sim))]
cmf_wp2_app::entry!(cmflab::run);

// the simulator has no menu
#[cfg(target_os = "none")]
cmf_wp2_app::app_icon!();

#[cfg(not(any(target_os = "none", wp2_sim)))]
fn main() {
    eprintln!("This app needs the watch or the simulator: run scripts/sim cmflab");
}
