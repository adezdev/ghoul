//! Windows appearance values used by the desktop shell.

/// Returns the user's Windows accent color as `#RRGGBB`.
///
/// The value comes from the per-user Accent key that Windows uses for menus
/// and controls. `None` means the value is missing or unreadable, and the
/// caller should use its fallback.
pub fn accent_color() -> Option<String> {
    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = hkcu
            .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent")
            .ok()?;
        let value: u32 = key.get_value("AccentColorMenu").ok()?;
        Some(color_from_dword(value))
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Returns whether Windows apps currently use the light theme.
///
/// A missing value counts as light, which matches a new Windows profile.
pub fn apps_use_light_theme() -> bool {
    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let value = hkcu
            .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
            .and_then(|key| key.get_value::<u32, _>("AppsUseLightTheme"));
        value.map_or(true, |value| value != 0)
    }
    #[cfg(not(windows))]
    {
        true
    }
}

#[cfg(windows)]
fn color_from_dword(value: u32) -> String {
    let red = value & 0xFF;
    let green = (value >> 8) & 0xFF;
    let blue = (value >> 16) & 0xFF;
    format!("#{red:02X}{green:02X}{blue:02X}")
}

#[cfg(all(test, windows))]
mod tests {
    use super::color_from_dword;

    #[test]
    fn reads_abgr_in_windows_order() {
        assert_eq!(color_from_dword(0x00D4_7800), "#0078D4");
        assert_eq!(color_from_dword(0x0000_0000), "#000000");
    }
}
