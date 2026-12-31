//! The sound Windows plays for a notification, for those it stays silent about.
use crate::util::reg_text;
use windows::core::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;

/// Which one that is; the user may have chosen another, or none.
const CHOSEN: &str = r"AppEvents\Schemes\Apps\.Default\Notification.Default\.Current";

/// Comes back when it is over. It ends nothing that is ringing already. From its file or by its name `PlaySound` would play
/// it only half as loud as Windows plays its notifications; from memory it does not.
pub fn play() {
    let file = reg_text(HKEY_CURRENT_USER, CHOSEN, "").filter(|f| !f.is_empty());
    if let Some(wav) = file.and_then(|f| std::fs::read(f).ok()).filter(|w| whole(w)) {
        let _ = unsafe { PlaySoundW(PCWSTR(wav.as_ptr() as _), None, SND_MEMORY | SND_SYNC | SND_NODEFAULT | SND_NOSTOP | SND_SYSTEM) };
    }
}
/// `PlaySound` is not told where the memory ends, and believes what the file says.
fn whole(wav: &[u8]) -> bool {
    let Some((head, _)) = wav.split_first_chunk::<12>() else { return false };
    let says = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
    head.starts_with(b"RIFF") && head.ends_with(b"WAVE") && says <= wav.len() - 8
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn half_a_file_is_not_played() {
        let wav = b"RIFF\x08\0\0\0WAVEdata";
        assert!(whole(wav) && !whole(&wav[..15]) && !whole(&wav[..11]) && !whole(b"") && !whole(b"RIFF\x04\0\0\0AVI data"));
    }
}
