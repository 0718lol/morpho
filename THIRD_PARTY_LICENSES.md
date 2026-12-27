# Third-Party Licenses & Engine Notices

Morpho's own source code (`crates/`, `src/`, `src-tauri/`, `scripts/`) is licensed under the [MIT License](LICENSE).

Morpho invokes external command-line conversion engines as separate child processes (never statically linked into Morpho binaries):

- **Morpho Lite / macOS builds** do **not** redistribute any third-party engine binaries; engines are discovered from your system or installed on demand from upstream sources.
- **Morpho Full (Windows offline bundle)** packages unmodified prebuilt binaries of the engines below for air-gapped offline convenience. Each bundled component remains governed by its own open-source license:

| Engine | Role in Morpho | License | Official Upstream & Source Code |
| :--- | :--- | :--- | :--- |
| **FFmpeg** (`ffmpeg`, `ffprobe`, gyan.dev essentials build) | Audio/video & HEIC/AVIF/WebP conversion | GPL-3.0 / LGPL-2.1+ (build-dependent; essentials build is GPL-3.0) | https://ffmpeg.org/download.html · https://www.gyan.dev/ffmpeg/builds/ |
| **LibreOffice** | Office document / spreadsheet / presentation conversion | MPL-2.0 (with LGPLv3+ / Apache-2.0 components) | https://www.libreoffice.org/about-us/source-code/ |
| **Poppler** (`pdftoppm`, `pdftotext`, `pdftohtml`, `pdfinfo`, `pdfseparate`, `pdfunite`) | PDF rendering, text extraction & layout parsing | GPL-2.0 / GPL-3.0 | https://poppler.freedesktop.org/ · https://github.com/oschwartz10612/poppler-windows |
| **Pandoc** | Markdown / HTML / EPUB / DOCX conversion | GPL-2.0-or-later | https://github.com/jgm/pandoc |
| **Tesseract OCR** + `tessdata_fast` | Optical character recognition & searchable PDF | Apache-2.0 | https://github.com/tesseract-ocr/tesseract · https://github.com/UB-Mannheim/tesseract |
| **QPDF** | PDF merge, split, rotate, delete, reorder, compress & AES-256 encryption | Apache-2.0 | https://github.com/qpdf/qpdf |

## Source Code Availability (Copyleft Components)

For any GPL/LGPL/MPL-licensed third-party binaries bundled in the Windows Full offline release, Morpho distributes them unmodified as downloaded by [`scripts/fetch_engines.py`](scripts/fetch_engines.py). Corresponding upstream source archives are available directly from the official project URLs listed above, or upon request by opening an issue at https://github.com/0718lol/morpho/issues.
