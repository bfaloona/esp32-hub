//! The hotspot password, and the line of the board's small screen that shows it. The password
//! never goes into [`Hub`](crate::Hub), so no page and no event line can show it.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

pub use ohs_core::password::*;

/// The screen with the password on its first line, in place of the mode line. A screen that
/// is off (no lines) stays off.
pub fn screen_with_password(mut lines: Vec<String>, password: &HotspotPassword) -> Vec<String> {
    if let Some(first) = lines.first_mut() {
        *first = format!("Pass {}", password.reveal());
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_password_line_fits_the_screen() {
        let lines: Vec<String> = ["Hub core mode", "Msgs 0 new 0", "Nodes 0", "Batt --"]
            .map(String::from)
            .into();
        // Invented random bytes, not a board's password.
        let password = generate([7; 16]);
        let shown = screen_with_password(lines, &password);
        assert_eq!(shown[0], alloc::format!("Pass {}", password.reveal()));
        assert_eq!(&shown[1..], ["Msgs 0 new 0", "Nodes 0", "Batt --"]);
        assert!(shown.iter().all(|line| line.chars().count() <= 21));
    }

    #[test]
    fn an_empty_screen_stays_empty() {
        assert!(screen_with_password(Vec::new(), &generate([7; 16])).is_empty());
    }
}
