//! Locate conversion engines (ffmpeg, libreoffice, poppler, tesseract, pandoc, qpdf).
//!
//! Search order for each binary:
//! 1. `MORPHO_ENGINES_DIR` env override
//! 2. Bundled `<exe dir>/engines` (Windows NSIS full installer / macOS Resources)
//! 3. Development `<repo>/engines`
//! 4. On-demand user engine cache (`default_user_engines_dir()`)
//! 5. System `PATH` (plus standard macOS Homebrew / LibreOffice.app locations)

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

#[derive(Debug, Clone)]
pub struct Engines {
    pub dir: PathBuf,
    pub user_dir: Option<PathBuf>,
}

fn exe(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

/// Persistent per-user directory where Lite builds store on-demand downloaded engines.
pub fn default_user_engines_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(local).join("morpho").join("engines");
        }
        if let Some(home) = std::env::var_os("USERPROFILE") {
            return PathBuf::from(home).join(".morpho").join("engines");
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("morpho")
                .join("engines");
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
            if !xdg.is_empty() {
                return PathBuf::from(xdg).join("morpho").join("engines");
            }
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("morpho")
                .join("engines");
        }
    }
    std::env::temp_dir().join("morpho-engines")
}

fn find_in_system_path(bin: &str) -> Option<PathBuf> {
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(bin);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        // GUI apps launched from Finder often miss Homebrew paths in PATH.
        for extra in ["/opt/homebrew/bin", "/usr/local/bin"] {
            let candidate = Path::new(extra).join(bin);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

impl Engines {
    pub fn from_dirs(dir: PathBuf, user_dir: Option<PathBuf>) -> Self {
        Self { dir, user_dir }
    }

    pub fn discover() -> Option<Engines> {
        let user_dir = default_user_engines_dir();
        let user_opt = Some(user_dir.clone());

        if let Some(dir) = std::env::var_os("MORPHO_ENGINES_DIR") {
            let dir = PathBuf::from(dir);
            if dir.is_dir() {
                return Some(Engines::from_dirs(dir, user_opt));
            }
        }
        if let Ok(exe_path) = std::env::current_exe() {
            if let Some(parent) = exe_path.parent() {
                let dir = parent.join("engines");
                if dir.is_dir() {
                    return Some(Engines::from_dirs(dir, user_opt));
                }
                // macOS .app layout: <exe>=Morpho.app/Contents/MacOS/<bin>,
                // resources land in Contents/Resources/engines
                #[cfg(target_os = "macos")]
                if let Some(dir) = parent
                    .parent()
                    .map(|p| p.join("Resources").join("engines"))
                {
                    if dir.is_dir() {
                        return Some(Engines::from_dirs(dir, user_opt));
                    }
                }
            }
        }
        // dev fallback: <repo>/engines two levels above this crate
        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let dir = manifest
            .parent()
            .and_then(|p| p.parent())
            .map(|p| p.join("engines"));
        if let Some(dir) = dir {
            if dir.is_dir() {
                return Some(Engines::from_dirs(dir, user_opt));
            }
        }
        if user_dir.is_dir() {
            return Some(Engines::from_dirs(user_dir, None));
        }
        None
    }

    /// Always returns an `Engines` handle: prefers discovered bundled/override dir,
    /// otherwise uses `default_user_engines_dir()` while still falling back to PATH.
    pub fn discover_or_default() -> Engines {
        Self::discover().unwrap_or_else(|| {
            let user_dir = default_user_engines_dir();
            Engines::from_dirs(user_dir, None)
        })
    }

    /// Like [`discover`] but fails with a precise error listing the searched dirs.
    pub fn discover_or_err() -> Result<Engines> {
        Self::discover().ok_or_else(|| {
            Error::EngineMissing(
                "any".into(),
                std::env::var("MORPHO_ENGINES_DIR")
                    .unwrap_or_else(|_| default_user_engines_dir().display().to_string()),
            )
        })
    }

    /// Writable directory where on-demand engine downloads should be installed.
    pub fn install_dir(&self) -> PathBuf {
        self.user_dir
            .clone()
            .unwrap_or_else(default_user_engines_dir)
    }

    pub fn optional(&self, rel: &str) -> Option<PathBuf> {
        let primary = self.dir.join(rel);
        if primary.is_file() {
            return Some(primary);
        }
        if let Some(user_dir) = &self.user_dir {
            let cached = user_dir.join(rel);
            if cached.is_file() {
                return Some(cached);
            }
        }
        None
    }

    fn optional_or_path(&self, rel: &str, bin_name: &str) -> Option<PathBuf> {
        self.optional(rel).or_else(|| find_in_system_path(&exe(bin_name)))
    }

    pub fn require(&self, rel: &str) -> Result<PathBuf> {
        self.optional(rel).ok_or_else(|| {
            Error::EngineMissing(rel.to_string(), self.dir.display().to_string())
        })
    }

    pub fn ffmpeg(&self) -> Result<PathBuf> {
        self.optional_or_path(&format!("ffmpeg/{}", exe("ffmpeg")), "ffmpeg")
            .ok_or_else(|| {
                Error::EngineMissing(
                    format!("ffmpeg/{}", exe("ffmpeg")),
                    self.dir.display().to_string(),
                )
            })
    }

    pub fn ffprobe(&self) -> Result<PathBuf> {
        self.optional_or_path(&format!("ffmpeg/{}", exe("ffprobe")), "ffprobe")
            .ok_or_else(|| {
                Error::EngineMissing(
                    format!("ffmpeg/{}", exe("ffprobe")),
                    self.dir.display().to_string(),
                )
            })
    }

    pub fn soffice(&self) -> Option<PathBuf> {
        // Prefer soffice.com (console subsystem): pipe-safe, emits progress.
        // The GUI soffice.exe launcher can deadlock when spawned
        // programmatically; soffice.com avoids that path entirely.
        // NOTE: literal filenames — do not build them with exe().
        #[cfg(windows)]
        let names = ["soffice.com", "soffice.bin", "soffice.exe"];
        #[cfg(not(windows))]
        let names = ["soffice", "soffice.bin"];
        for base in std::iter::once(&self.dir).chain(self.user_dir.iter()) {
            for name in names {
                let p = base.join("libreoffice/program").join(name);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
        #[cfg(target_os = "macos")]
        {
            let mac_app = Path::new("/Applications/LibreOffice.app/Contents/MacOS/soffice");
            if mac_app.is_file() {
                return Some(mac_app.to_path_buf());
            }
        }
        for name in names {
            if let Some(p) = find_in_system_path(name) {
                return Some(p);
            }
        }
        None
    }

    pub fn pdftoppm(&self) -> Option<PathBuf> {
        self.optional_or_path(&format!("poppler/{}", exe("pdftoppm")), "pdftoppm")
    }

    pub fn pdftotext(&self) -> Option<PathBuf> {
        self.optional_or_path(&format!("poppler/{}", exe("pdftotext")), "pdftotext")
    }

    pub fn pdftohtml(&self) -> Option<PathBuf> {
        self.optional_or_path(&format!("poppler/{}", exe("pdftohtml")), "pdftohtml")
    }

    pub fn tesseract(&self) -> Option<PathBuf> {
        self.optional_or_path(&format!("tesseract/{}", exe("tesseract")), "tesseract")
    }

    pub fn tessdata(&self) -> Option<PathBuf> {
        for base in std::iter::once(&self.dir).chain(self.user_dir.iter()) {
            let dir = base.join("tesseract/tessdata");
            if dir.is_dir() {
                return Some(dir);
            }
        }
        #[cfg(target_os = "macos")]
        {
            for dir in [
                "/opt/homebrew/share/tessdata",
                "/usr/local/share/tessdata",
            ] {
                let p = Path::new(dir);
                if p.is_dir() {
                    return Some(p.to_path_buf());
                }
            }
        }
        #[cfg(target_os = "linux")]
        {
            for dir in [
                "/usr/share/tesseract-ocr/5/tessdata",
                "/usr/share/tesseract-ocr/4.00/tessdata",
                "/usr/share/tessdata",
            ] {
                let p = Path::new(dir);
                if p.is_dir() {
                    return Some(p.to_path_buf());
                }
            }
        }
        None
    }

    pub fn pandoc(&self) -> Option<PathBuf> {
        self.optional_or_path(&format!("pandoc/{}", exe("pandoc")), "pandoc")
    }

    pub fn qpdf(&self) -> Option<PathBuf> {
        self.optional_or_path(&format!("qpdf/{}", exe("qpdf")), "qpdf")
    }

    /// Per-engine availability report for the UI.
    pub fn status(&self) -> Vec<(String, bool)> {
        vec![
            ("ffmpeg".into(), self.ffmpeg().is_ok()),
            ("libreoffice".into(), self.soffice().is_some()),
            ("poppler".into(), {
                self.pdftoppm().is_some()
                    && self.pdftotext().is_some()
                    && self.pdftohtml().is_some()
            }),
            ("tesseract".into(), self.tesseract().is_some()),
            ("pandoc".into(), self.pandoc().is_some()),
            ("qpdf".into(), self.qpdf().is_some()),
        ]
    }
}

/// Env-file helper: engines like tesseract need their data dir on PATH env.
pub fn with_env(cmd: &mut tokio::process::Command, key: &str, val: &Path) {
    cmd.env(key, val);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optional_falls_back_to_user_dir() {
        let bundled = tempfile::tempdir().unwrap();
        let user = tempfile::tempdir().unwrap();
        let pandoc_dir = user.path().join("pandoc");
        std::fs::create_dir_all(&pandoc_dir).unwrap();
        let bin = pandoc_dir.join(exe("pandoc"));
        std::fs::write(&bin, b"stub").unwrap();

        let engines = Engines::from_dirs(bundled.path().to_path_buf(), Some(user.path().to_path_buf()));
        assert_eq!(engines.optional(&format!("pandoc/{}", exe("pandoc"))), Some(bin));
    }

    #[test]
    fn default_user_dir_is_non_empty() {
        let dir = default_user_engines_dir();
        assert!(dir.ends_with("engines"));
    }
}
