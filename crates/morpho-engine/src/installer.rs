//! On-demand conversion engine installer for Morpho Lite builds.
//!
//! Keeps the desktop installer lightweight (~10-15 MB) by downloading optional
//! conversion engines only when the user actually needs them:
//! - Windows: downloads portable archives via built-in `curl.exe` + `tar.exe`
//!   into `%LOCALAPPDATA%\morpho\engines`.
//! - macOS: installs the matching Homebrew formula/cask when `brew` is available.
//! - Linux: returns the exact distro package command for transparent installs.

use std::path::Path;

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct EngineDescriptor {
    pub id: &'static str,
    pub label: &'static str,
    pub purpose_zh: &'static str,
    pub purpose_en: &'static str,
    pub approx_size: &'static str,
}

pub const ENGINE_CATALOG: &[EngineDescriptor] = &[
    EngineDescriptor {
        id: "ffmpeg",
        label: "FFmpeg",
        purpose_zh: "音视频与 HEIC/AVIF/WebP 转换",
        purpose_en: "Audio/Video & HEIC/AVIF/WebP conversion",
        approx_size: "~35 MB",
    },
    EngineDescriptor {
        id: "pandoc",
        label: "Pandoc",
        purpose_zh: "Markdown / HTML / EPUB / DOCX 互转",
        purpose_en: "Markdown / HTML / EPUB / DOCX conversion",
        approx_size: "~25 MB",
    },
    EngineDescriptor {
        id: "poppler",
        label: "Poppler",
        purpose_zh: "PDF 渲染图片与文本提取",
        purpose_en: "PDF to image rendering & text extraction",
        approx_size: "~18 MB",
    },
    EngineDescriptor {
        id: "qpdf",
        label: "QPDF",
        purpose_zh: "PDF 合并 / 拆分 / 加密 / 压缩",
        purpose_en: "PDF merge / split / encrypt / compress",
        approx_size: "~8 MB",
    },
    EngineDescriptor {
        id: "tesseract",
        label: "Tesseract OCR",
        purpose_zh: "扫描件识别与可搜索 PDF（中/英）",
        purpose_en: "Scan OCR & searchable PDF (EN/ZH)",
        approx_size: "~45 MB",
    },
    EngineDescriptor {
        id: "libreoffice",
        label: "LibreOffice",
        purpose_zh: "Word / Excel / PPT / RTF 办公文档转换",
        purpose_en: "Word / Excel / PPT / RTF office documents",
        approx_size: "~350 MB",
    },
];

#[cfg(any(windows, test))]
const LIBREOFFICE_STABLE_INDEX: &str =
    "https://download.documentfoundation.org/libreoffice/stable/";
#[cfg(any(windows, test))]
const LIBREOFFICE_FALLBACK_VERSIONS: &[&str] = &["26.2.7", "26.8.4"];

#[cfg(any(windows, test))]
fn parse_version_tuple(v: &str) -> Option<(u32, u32, u32)> {
    let mut parts = v.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

#[cfg(any(windows, test))]
fn parse_libreoffice_stable_versions(html: &str) -> Vec<String> {
    let mut parsed: Vec<((u32, u32, u32), String)> = Vec::new();
    let mut rest = html;
    while let Some(idx) = rest.find("href=\"") {
        rest = &rest[idx + 6..];
        let Some(end) = rest.find('"') else {
            break;
        };
        let href = &rest[..end];
        if let Some(ver) = href.strip_suffix('/') {
            if let Some(tuple) = parse_version_tuple(ver) {
                if !parsed.iter().any(|(t, _)| *t == tuple) {
                    parsed.push((tuple, ver.to_string()));
                }
            }
        }
        rest = &rest[end + 1..];
    }
    parsed.sort_by(|a, b| b.0.cmp(&a.0));
    parsed.into_iter().map(|(_, v)| v).collect()
}

#[cfg(any(windows, test))]
fn libreoffice_msi_url(version: &str) -> String {
    format!(
        "{LIBREOFFICE_STABLE_INDEX}{version}/win/x86_64/LibreOffice_{version}_Win_x86-64.msi"
    )
}

#[cfg(any(windows, test))]
fn libreoffice_candidate_urls(index_html: Option<&str>) -> Vec<String> {
    let mut versions = index_html
        .map(parse_libreoffice_stable_versions)
        .unwrap_or_default();
    for fallback in LIBREOFFICE_FALLBACK_VERSIONS {
        if !versions.iter().any(|v| v == fallback) {
            versions.push((*fallback).to_string());
        }
    }
    versions.iter().map(|v| libreoffice_msi_url(v)).collect()
}

#[cfg(any(windows, test))]
fn parse_sha256_sidecar(raw: &str) -> Option<String> {
    let token = raw.split_whitespace().next()?;
    if token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(token.to_ascii_lowercase())
    } else {
        None
    }
}

#[cfg(any(windows, test))]
fn parse_certutil_sha256(stdout: &str) -> Option<String> {
    for line in stdout.lines() {
        let compact: String = line.chars().filter(|c| !c.is_ascii_whitespace()).collect();
        if compact.len() == 64 && compact.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Some(compact.to_ascii_lowercase());
        }
    }
    None
}

pub fn catalog() -> &'static [EngineDescriptor] {
    ENGINE_CATALOG
}

pub fn is_valid_engine(name: &str) -> bool {
    ENGINE_CATALOG.iter().any(|e| e.id == name)
}

/// Install a single engine by id into `target_dir` (Windows) or via system package manager (macOS).
pub async fn install_engine(name: &str, target_dir: &Path) -> std::result::Result<String, String> {
    if !is_valid_engine(name) {
        return Err(format!(
            "unknown engine '{name}'; expected one of: ffmpeg, pandoc, poppler, qpdf, tesseract, libreoffice"
        ));
    }

    #[cfg(windows)]
    {
        install_windows(name, target_dir).await
    }

    #[cfg(target_os = "macos")]
    {
        let _ = target_dir;
        install_macos(name).await
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = target_dir;
        let pkg = match name {
            "ffmpeg" => "ffmpeg",
            "pandoc" => "pandoc",
            "poppler" => "poppler-utils",
            "qpdf" => "qpdf",
            "tesseract" => "tesseract-ocr tesseract-ocr-chi-sim",
            "libreoffice" => "libreoffice",
            _ => name,
        };
        Err(format!(
            "Install {name} via your package manager, e.g.: sudo apt install -y {pkg}"
        ))
    }
}

#[cfg(target_os = "macos")]
fn find_brew() -> Option<std::path::PathBuf> {
    for candidate in ["/opt/homebrew/bin/brew", "/usr/local/bin/brew"] {
        let p = Path::new(candidate);
        if p.is_file() {
            return Some(p.to_path_buf());
        }
    }
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|d| d.join("brew"))
            .find(|p| p.is_file())
    })
}

#[cfg(target_os = "macos")]
async fn install_macos(name: &str) -> std::result::Result<String, String> {
    let brew = find_brew().ok_or_else(|| {
        format!(
            "Homebrew not found. Install Homebrew (https://brew.sh) then run: brew install {}",
            if name == "libreoffice" { "--cask libreoffice" } else { name }
        )
    })?;

    let args: Vec<&str> = match name {
        "ffmpeg" => vec!["install", "ffmpeg"],
        "pandoc" => vec!["install", "pandoc"],
        "poppler" => vec!["install", "poppler"],
        "qpdf" => vec!["install", "qpdf"],
        "tesseract" => vec!["install", "tesseract", "tesseract-lang"],
        "libreoffice" => vec!["install", "--cask", "libreoffice"],
        _ => return Err(format!("unsupported engine: {name}")),
    };

    let output = tokio::process::Command::new(&brew)
        .args(&args)
        .output()
        .await
        .map_err(|e| format!("failed to launch brew: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let tail: String = stderr.lines().rev().take(6).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n");
        return Err(format!("brew install {name} failed:\n{tail}"));
    }

    Ok(format!("installed {name} via Homebrew"))
}

#[cfg(windows)]
async fn run_cmd(prog: &str, args: &[&str]) -> std::result::Result<(), String> {
    let output = tokio::process::Command::new(prog)
        .args(args)
        .output()
        .await
        .map_err(|e| format!("failed to run {prog}: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("{prog} failed: {}", stderr.trim()));
    }
    Ok(())
}

#[cfg(windows)]
fn find_file_recursive(root: &Path, filename_lower: &str) -> Option<std::path::PathBuf> {
    let entries = std::fs::read_dir(root).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(hit) = find_file_recursive(&path, filename_lower) {
                return Some(hit);
            }
        } else if path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case(filename_lower))
        {
            return Some(path);
        }
    }
    None
}

#[cfg(windows)]
fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let target = dst.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir_recursive(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

#[cfg(windows)]
async fn verify_file_sha256_windows(file: &Path, expected_hex: &str) -> std::result::Result<(), String> {
    let file_s = file.to_string_lossy().to_string();
    let output = tokio::process::Command::new("certutil")
        .args(["-hashfile", &file_s, "SHA256"])
        .output()
        .await
        .map_err(|e| format!("failed to run certutil for SHA-256 verification: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("certutil failed: {}", stderr.trim()));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let actual = parse_certutil_sha256(&stdout)
        .ok_or_else(|| "could not parse SHA-256 digest from certutil output".to_string())?;
    if actual != expected_hex.to_ascii_lowercase() {
        let _ = std::fs::remove_file(file);
        return Err(format!(
            "SHA-256 mismatch: expected {}, got {actual}",
            expected_hex.to_ascii_lowercase()
        ));
    }
    Ok(())
}

#[cfg(windows)]
async fn download_and_extract_zip(url: &str, tmp_dir: &Path) -> std::result::Result<(), String> {
    let archive = tmp_dir.join("engine.zip");
    let archive_s = archive.to_string_lossy().to_string();
    let extract_s = tmp_dir.to_string_lossy().to_string();
    run_cmd("curl.exe", &["-L", "--fail", "--retry", "3", "-o", &archive_s, url]).await?;
    run_cmd("tar.exe", &["-xf", &archive_s, "-C", &extract_s]).await?;
    Ok(())
}

#[cfg(windows)]
async fn install_windows(name: &str, target_dir: &Path) -> std::result::Result<String, String> {
    std::fs::create_dir_all(target_dir).map_err(|e| format!("create engines dir failed: {e}"))?;
    let tmp = tempfile::tempdir().map_err(|e| format!("tempdir failed: {e}"))?;

    match name {
        "ffmpeg" => {
            download_and_extract_zip(
                "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip",
                tmp.path(),
            )
            .await?;
            let ffmpeg = find_file_recursive(tmp.path(), "ffmpeg.exe")
                .ok_or("ffmpeg.exe not found in archive")?;
            let bin_dir = ffmpeg.parent().ok_or("invalid ffmpeg path")?;
            let out = target_dir.join("ffmpeg");
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            for f in ["ffmpeg.exe", "ffprobe.exe"] {
                std::fs::copy(bin_dir.join(f), out.join(f)).map_err(|e| e.to_string())?;
            }
            Ok(format!("installed ffmpeg into {}", out.display()))
        }
        "pandoc" => {
            download_and_extract_zip(
                "https://github.com/jgm/pandoc/releases/download/3.11/pandoc-3.11-windows-x86_64.zip",
                tmp.path(),
            )
            .await?;
            let exe = find_file_recursive(tmp.path(), "pandoc.exe")
                .ok_or("pandoc.exe not found in archive")?;
            let out = target_dir.join("pandoc");
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            std::fs::copy(exe, out.join("pandoc.exe")).map_err(|e| e.to_string())?;
            Ok(format!("installed pandoc into {}", out.display()))
        }
        "poppler" => {
            download_and_extract_zip(
                "https://github.com/oschwartz10612/poppler-windows/releases/download/v26.07.0-0/Release-26.07.0-0.zip",
                tmp.path(),
            )
            .await?;
            let pdftoppm = find_file_recursive(tmp.path(), "pdftoppm.exe")
                .ok_or("pdftoppm.exe not found in archive")?;
            let bin_dir = pdftoppm.parent().ok_or("invalid poppler path")?;
            let out = target_dir.join("poppler");
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            for entry in std::fs::read_dir(bin_dir).map_err(|e| e.to_string())?.flatten() {
                let p = entry.path();
                if p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("exe") || e.eq_ignore_ascii_case("dll"))
                {
                    std::fs::copy(&p, out.join(entry.file_name())).map_err(|e| e.to_string())?;
                }
            }
            Ok(format!("installed poppler into {}", out.display()))
        }
        "qpdf" => {
            let api_json = tmp.path().join("qpdf-release.json");
            let api_s = api_json.to_string_lossy().to_string();
            run_cmd(
                "curl.exe",
                &[
                    "-L",
                    "--fail",
                    "-H",
                    "User-Agent: morpho-installer/0.1",
                    "-o",
                    &api_s,
                    "https://api.github.com/repos/qpdf/qpdf/releases/latest",
                ],
            )
            .await?;
            let raw = std::fs::read_to_string(&api_json).map_err(|e| e.to_string())?;
            let v: serde_json::Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
            let url = v["assets"]
                .as_array()
                .and_then(|arr| {
                    arr.iter().find_map(|a| {
                        let name = a["name"].as_str()?;
                        if name.ends_with("mingw64.zip") || name.ends_with("msvc64.zip") {
                            a["browser_download_url"].as_str().map(str::to_string)
                        } else {
                            None
                        }
                    })
                })
                .ok_or("no Windows qpdf asset found in latest GitHub release")?;
            download_and_extract_zip(&url, tmp.path()).await?;
            let qpdf = find_file_recursive(tmp.path(), "qpdf.exe")
                .ok_or("qpdf.exe not found in archive")?;
            let bin_dir = qpdf.parent().ok_or("invalid qpdf path")?;
            let out = target_dir.join("qpdf");
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            for entry in std::fs::read_dir(bin_dir).map_err(|e| e.to_string())?.flatten() {
                let p = entry.path();
                if p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("exe") || e.eq_ignore_ascii_case("dll"))
                {
                    std::fs::copy(&p, out.join(entry.file_name())).map_err(|e| e.to_string())?;
                }
            }
            Ok(format!("installed qpdf into {}", out.display()))
        }
        "libreoffice" => {
            let msi = tmp.path().join("libreoffice.msi");
            let msi_s = msi.to_string_lossy().to_string();
            let extract_dir = tmp.path().join("lo");
            let target_arg = format!("TARGETDIR={}", extract_dir.display());
            let index_file = tmp.path().join("lo-index.html");
            let index_s = index_file.to_string_lossy().to_string();
            let index_html = run_cmd(
                "curl.exe",
                &["-L", "--fail", "--max-time", "15", "-o", &index_s, LIBREOFFICE_STABLE_INDEX],
            )
            .await
            .ok()
            .and_then(|()| std::fs::read_to_string(&index_file).ok());
            let candidates = libreoffice_candidate_urls(index_html.as_deref());
            let mut last_err = String::from("no LibreOffice download URL available");
            let mut downloaded = false;
            let sha_file = tmp.path().join("libreoffice.msi.sha256");
            let sha_s = sha_file.to_string_lossy().to_string();
            for url in &candidates {
                match run_cmd(
                    "curl.exe",
                    &["-L", "--fail", "--retry", "3", "-o", &msi_s, url],
                )
                .await
                {
                    Ok(()) => {
                        let sha_url = format!("{url}.sha256");
                        if let Err(e) = run_cmd(
                            "curl.exe",
                            &["-L", "--fail", "--max-time", "15", "-o", &sha_s, &sha_url],
                        )
                        .await
                        {
                            let _ = std::fs::remove_file(&msi);
                            last_err = format!("{sha_url}: {e}");
                            continue;
                        }
                        let raw_sha = std::fs::read_to_string(&sha_file).unwrap_or_default();
                        let Some(expected) = parse_sha256_sidecar(&raw_sha) else {
                            let _ = std::fs::remove_file(&msi);
                            last_err = format!("{sha_url}: invalid SHA-256 sidecar format");
                            continue;
                        };
                        if let Err(e) = verify_file_sha256_windows(&msi, &expected).await {
                            last_err = format!("{url}: {e}");
                            continue;
                        }
                        downloaded = true;
                        break;
                    }
                    Err(e) => {
                        last_err = format!("{url}: {e}");
                    }
                }
            }
            if !downloaded {
                return Err(format!("failed to download LibreOffice MSI ({last_err})"));
            }
            run_cmd("msiexec", &["/a", &msi_s, "/qn", &target_arg]).await?;
            let soffice = find_file_recursive(&extract_dir, "soffice.exe")
                .ok_or("soffice.exe not found after MSI extract")?;
            let product_root = soffice
                .parent()
                .and_then(|p| {
                    if p.file_name().is_some_and(|n| n == "program") {
                        p.parent()
                    } else {
                        Some(p)
                    }
                })
                .ok_or("invalid LibreOffice layout")?;
            let out = target_dir.join("libreoffice");
            copy_dir_recursive(product_root, &out).map_err(|e| e.to_string())?;
            Ok(format!("installed libreoffice into {}", out.display()))
        }
        "tesseract" => {
            // Try winget first for clean unattended Windows install; fall back to clear guidance.
            let winget = run_cmd(
                "winget",
                &[
                    "install",
                    "--id",
                    "UB-Mannheim.TesseractOCR",
                    "--silent",
                    "--accept-package-agreements",
                    "--accept-source-agreements",
                ],
            )
            .await;
            match winget {
                Ok(()) => Ok("installed tesseract via winget".into()),
                Err(_) => Err(
                    "Install Tesseract OCR via `winget install UB-Mannheim.TesseractOCR` or use the Morpho Full offline installer.".into()
                ),
            }
        }
        _ => Err(format!("unsupported engine: {name}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_lists_all_six_engines() {
        let ids: Vec<&str> = catalog().iter().map(|e| e.id).collect();
        assert_eq!(
            ids,
            vec!["ffmpeg", "pandoc", "poppler", "qpdf", "tesseract", "libreoffice"]
        );
        assert!(is_valid_engine("ffmpeg"));
        assert!(!is_valid_engine("rm -rf /"));
    }

    #[tokio::test]
    async fn rejects_unknown_engine_name() {
        let tmp = tempfile::tempdir().unwrap();
        let err = install_engine("not-an-engine", tmp.path()).await.unwrap_err();
        assert!(err.contains("unknown engine"));
    }

    #[test]
    fn parses_libreoffice_stable_index_and_falls_back() {
        let html = r#"
            <a href="../">../</a>
            <a href="25.8.7/">25.8.7/</a>
            <a href="26.2.7/">26.2.7/</a>
            <a href="26.8.4/">26.8.4/</a>
            <a href="26.10.1/">26.10.1/</a>
        "#;
        let versions = parse_libreoffice_stable_versions(html);
        assert_eq!(versions, vec!["26.10.1", "26.8.4", "26.2.7", "25.8.7"]);
        let urls = libreoffice_candidate_urls(Some(html));
        assert_eq!(
            urls[0],
            "https://download.documentfoundation.org/libreoffice/stable/26.10.1/win/x86_64/LibreOffice_26.10.1_Win_x86-64.msi"
        );
        let fallback_urls = libreoffice_candidate_urls(None);
        assert!(fallback_urls.iter().any(|u| u.contains("26.2.7")));
    }

    #[test]
    fn parses_sha256_sidecar_and_certutil_output() {
        let sidecar = "ee44cbdb322e78eb730ccc4f6a3363443f71918b8ac7970dd3297a44da4588db  LibreOffice_26.8.4_Win_x86-64.msi\n";
        assert_eq!(
            parse_sha256_sidecar(sidecar).as_deref(),
            Some("ee44cbdb322e78eb730ccc4f6a3363443f71918b8ac7970dd3297a44da4588db")
        );
        assert!(parse_sha256_sidecar("not-a-hash").is_none());

        let certutil_en = "SHA256 hash of libreoffice.msi:\r\nEE44CBDB322E78EB730CCC4F6A3363443F71918B8AC7970DD3297A44DA4588DB\r\nCertUtil: -hashfile command completed successfully.\r\n";
        assert_eq!(
            parse_certutil_sha256(certutil_en).as_deref(),
            Some("ee44cbdb322e78eb730ccc4f6a3363443f71918b8ac7970dd3297a44da4588db")
        );
        let certutil_spaced = "SHA256 哈希:\r\nee 44 cb db 32 2e 78 eb 73 0c cc 4f 6a 33 63 44 3f 71 91 8b 8a c7 97 0d d3 29 7a 44 da 45 88 db\r\n";
        assert_eq!(
            parse_certutil_sha256(certutil_spaced).as_deref(),
            Some("ee44cbdb322e78eb730ccc4f6a3363443f71918b8ac7970dd3297a44da4588db")
        );
    }
}
