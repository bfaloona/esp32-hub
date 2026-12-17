//! The P4 hub firmware for the display board: start the platform layer, bring
//! up the board, and run one app on the base. This file names the app; the
//! base and the platform layer do the work.

mod platform;

use p4_hub_base::shell::{self, Shell};
use p4_hub_demo::Demo;

fn main() {
    let boot = platform::start();
    let mut shell = Shell::<platform::Esp>::start(boot);
    shell.pause_after_resets();
    let hw = platform::board_up(shell::redraw, shell.skip_optional());
    let home = platform::nvs::start(shell.last_reset_abnormal(), shell.boots());
    // R2-6 (crash record) puts its commit here: home.open(NS_CRASH), on the main task.
    let store = home.load_settings();
    shell.run(hw, store, &mut Demo::new("esp32-hub (Rust, lv_bevy_ecs)"));
}
