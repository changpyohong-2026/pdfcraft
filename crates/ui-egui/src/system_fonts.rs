//! The last-resort interface font: one face already installed on this machine.
//!
//! The embedded faces (Inter, egui's defaults, craft-fonts) come first in every family; this one
//! only draws characters none of them has, such as an Arabic file name in a build without
//! craft-fonts. It is read at runtime and never embedded or shipped (AGENTS.md §1.4), and
//! `PDFCRAFT_SYSTEM_FONTS=0` turns it off (published screenshots do).

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use egui::FontData;

/// Larger files are not read: a font path is still untrusted input.
const MAX_BYTES: u64 = 32 << 20;
/// Faces tried in a collection (`.ttc`).
const MAX_FACES: u32 = 16;
/// Arabic letter alef: the face must have it to be worth loading.
const PROBE: char = '\u{0627}';

/// The installed fallback face, read once. `None` when it is turned off or no candidate fits.
pub fn fallback() -> Option<Arc<FontData>> {
    static CACHE: OnceLock<Option<Arc<FontData>>> = OnceLock::new();
    CACHE.get_or_init(load).clone()
}

fn load() -> Option<Arc<FontData>> {
    if std::env::var_os("PDFCRAFT_SYSTEM_FONTS").is_some_and(|v| v == "0") {
        return None;
    }
    candidates().iter().find_map(|path| read(path))
}

/// Interface faces the user chose, read from `~/.config/craft-ui-fonts/` (or
/// `$XDG_CONFIG_HOME/craft-ui-fonts/`, shared by the Crafting Apps): `regular.ttf`, `medium.ttf`, `semibold.ttf`, each
/// optional (symlinks work). They are the user's own installed files, read at runtime and never
/// embedded (AGENTS.md §1.4). `PDFCRAFT_UI_FONTS=0` turns them off.
pub fn user_faces() -> Vec<(&'static str, Arc<FontData>)> {
    if std::env::var_os("PDFCRAFT_UI_FONTS").is_some_and(|v| v == "0") {
        return Vec::new();
    }
    let Some(dir) = ui_fonts_dir() else {
        return Vec::new();
    };
    ["regular", "medium", "semibold"]
        .into_iter()
        .filter_map(|slot| {
            let path = dir.join(format!("{slot}.ttf"));
            let meta = std::fs::metadata(&path).ok()?;
            if !meta.is_file() || meta.len() > MAX_BYTES {
                return None;
            }
            let bytes = std::fs::read(&path).ok()?;
            let index = face_with(&bytes, 'A')?;
            let mut data = FontData::from_owned(bytes);
            data.index = index;
            log::info!("interface font {slot}: {}", path.display());
            Some((slot, Arc::new(data)))
        })
        .collect()
}

/// Hangul syllable 한 and compatibility jamo ㄱ (what an input method's preedit shows): a face must
/// map both to serve Korean labels and composition.
const HANGUL_PROBES: [char; 2] = ['\u{D55C}', '\u{3131}'];

/// An installed face with Hangul, read once at runtime, never embedded (AGENTS.md §1.4). The
/// override faces in `~/.config/craft-ui-fonts/` and the embedded faces have no Hangul, so without
/// it Korean labels and IME preedit show replacement boxes. `None` when
/// `PDFCRAFT_SYSTEM_FONTS=0` or no candidate fits.
pub fn hangul() -> Option<Arc<FontData>> {
    static CACHE: OnceLock<Option<Arc<FontData>>> = OnceLock::new();
    CACHE.get_or_init(load_hangul).clone()
}

fn load_hangul() -> Option<Arc<FontData>> {
    if std::env::var_os("PDFCRAFT_SYSTEM_FONTS").is_some_and(|v| v == "0") {
        return None;
    }
    hangul_candidates().iter().find_map(|path| read_hangul(path))
}

/// The user's `fallback.ttc`/`fallback.otf`/`fallback.ttf` in the shared craft-ui-fonts folder,
/// then Noto Sans CJK Regular where Debian and Ubuntu install it (`fonts-noto-cjk`).
fn hangul_candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(dir) = ui_fonts_dir() {
        out.extend(["fallback.ttc", "fallback.otf", "fallback.ttf"].iter().map(|f| dir.join(f)));
    }
    if !cfg!(any(windows, target_os = "macos")) {
        out.push(PathBuf::from("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"));
    }
    out
}

fn read_hangul(path: &Path) -> Option<Arc<FontData>> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let index = korean_face(&bytes)?;
    let mut data = FontData::from_owned(bytes);
    data.index = index;
    log::info!("interface Hangul fallback: {} (face {index})", path.display());
    Some(Arc::new(data))
}

/// In a collection, the Korean proportional face (family name ending in " KR", not Mono) so
/// shared Han characters take Korean forms; otherwise the first face with Hangul.
fn korean_face(bytes: &[u8]) -> Option<u32> {
    use skrifa::MetadataProvider as _;
    let with_hangul =
        |index: u32| skrifa::FontRef::from_index(bytes, index).ok().filter(|font| HANGUL_PROBES.iter().all(|&c| font.charmap().map(c).is_some()));
    let family = |font: &skrifa::FontRef| font.localized_strings(skrifa::string::StringId::FAMILY_NAME).english_or_first().map(|s| s.to_string());
    let korean = (0..MAX_FACES)
        .find(|&index| with_hangul(index).and_then(|font| family(&font)).is_some_and(|name| name.ends_with(" KR") && !name.contains("Mono")));
    korean.or_else(|| (0..MAX_FACES).find(|&index| with_hangul(index).is_some()))
}

/// `$XDG_CONFIG_HOME/craft-ui-fonts` or `~/.config/craft-ui-fonts`.
fn ui_fonts_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".config")))?;
    Some(base.join("craft-ui-fonts"))
}

/// Well-known locations of faces with broad script coverage, best first.
fn candidates() -> Vec<PathBuf> {
    if cfg!(windows) {
        let dir = std::env::var_os("WINDIR").or_else(|| std::env::var_os("SystemRoot")).map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
        ["segoeui.ttf", "tahoma.ttf", "arial.ttf"].iter().map(|f| dir.join("Fonts").join(f)).collect()
    } else if cfg!(target_os = "macos") {
        ["/System/Library/Fonts/SFArabic.ttf", "/System/Library/Fonts/GeezaPro.ttc", "/System/Library/Fonts/Supplemental/Arial.ttf"]
            .iter()
            .map(PathBuf::from)
            .collect()
    } else {
        let files = [
            "truetype/noto/NotoSansArabic-Regular.ttf",
            "noto/NotoSansArabic-Regular.ttf",
            "google-noto/NotoSansArabic-Regular.ttf",
            "truetype/dejavu/DejaVuSans.ttf",
            "TTF/DejaVuSans.ttf",
            "dejavu/DejaVuSans.ttf",
            "dejavu-sans-fonts/DejaVuSans.ttf",
        ];
        ["/usr/share/fonts", "/usr/local/share/fonts"].iter().flat_map(|dir| files.iter().map(move |f| Path::new(dir).join(f))).collect()
    }
}

fn read(path: &Path) -> Option<Arc<FontData>> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let index = face_with(&bytes, PROBE)?;
    let mut data = FontData::from_owned(bytes);
    data.index = index;
    log::info!("interface font fallback: {}", path.display());
    Some(Arc::new(data))
}

/// The first face of the file that parses and maps `c`. egui parses fonts with the same skrifa,
/// so a face accepted here is one it can load.
fn face_with(bytes: &[u8], c: char) -> Option<u32> {
    use skrifa::MetadataProvider as _;
    (0..MAX_FACES).find(|&index| skrifa::FontRef::from_index(bytes, index).is_ok_and(|font| font.charmap().map(c).is_some()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn broken_and_missing_files_are_skipped() {
        assert_eq!(face_with(b"", PROBE), None);
        assert_eq!(face_with(b"not a font at all", PROBE), None);
        assert_eq!(face_with(&[0u8; 4096], PROBE), None);
        assert!(read(Path::new("definitely/not/here.ttf")).is_none());
        // A directory is not a font.
        assert!(read(&std::env::temp_dir()).is_none());
    }

    #[test]
    fn a_face_without_the_probe_is_rejected() {
        // Inter is Latin, Greek and Cyrillic only.
        let inter = include_bytes!("../../../assets/fonts/Inter-Regular.ttf");
        assert_eq!(face_with(inter, PROBE), None);
        assert_eq!(face_with(inter, 'A'), Some(0));
    }

    #[test]
    fn a_face_without_hangul_is_not_a_korean_face() {
        let inter = include_bytes!("../../../assets/fonts/Inter-Regular.ttf");
        assert_eq!(korean_face(inter), None);
        assert_eq!(korean_face(b"not a font"), None);
        assert!(read_hangul(Path::new("definitely/not/here.ttc")).is_none());
    }

    /// On a machine with Debian's Noto Sans CJK collection, the Korean face (index 1 there; JP
    /// is 0) is picked, not merely the first face with Hangul.
    #[test]
    fn the_korean_face_of_a_cjk_collection_is_chosen() {
        let path = Path::new("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc");
        let Ok(bytes) = std::fs::read(path) else {
            eprintln!("skipping: {} is not installed", path.display());
            return;
        };
        use skrifa::MetadataProvider as _;
        let index = korean_face(&bytes).expect("the collection has Hangul");
        let font = skrifa::FontRef::from_index(&bytes, index).unwrap();
        let name = font.localized_strings(skrifa::string::StringId::FAMILY_NAME).english_or_first().unwrap().to_string();
        assert_eq!(name, "Noto Sans CJK KR");
    }

    #[test]
    fn candidates_are_absolute_font_files() {
        let list = candidates();
        assert!(!list.is_empty());
        assert!(list.iter().all(|p| p.extension().is_some_and(|e| e == "ttf" || e == "ttc")));
    }
}
