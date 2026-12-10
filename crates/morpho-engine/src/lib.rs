//! Morpho core conversion engine — pure library shared by the GUI and CLI.

pub mod av;
pub mod docs;
pub mod engines;
pub mod error;
pub mod format;
pub mod image;
pub mod installer;
pub mod ocr;
pub mod office;
pub mod pdfs;
pub mod pdfword;
pub mod queue;
pub mod route;

pub use error::{Error, Result};
pub use format::{Category, Format};
pub use queue::{JobEngine, JobEvent, JobOptions, MatrixEntry};

#[cfg(test)]
mod tests {
    use crate::format::Format;
    use crate::format::Format::*;
    use crate::route::{plan, Pipeline};

    fn pipelines(src: Format, dst: Format) -> Option<Vec<Pipeline>> {
        plan(src, dst).map(|p| p.steps.iter().map(|s| s.pipeline).collect())
    }

    #[test]
    fn routes_native_images() {
        assert_eq!(pipelines(Png, Webp), Some(vec![Pipeline::Ffmpeg]));
        assert_eq!(pipelines(Jpg, Ico), Some(vec![Pipeline::NativeImage]));
        assert_eq!(pipelines(Webp, Png), Some(vec![Pipeline::NativeImage]));
    }

    #[test]
    fn routes_exotic_images_via_ffmpeg() {
        assert_eq!(pipelines(Avif, Png), Some(vec![Pipeline::Ffmpeg]));
        assert_eq!(pipelines(Heic, Webp), Some(vec![Pipeline::Ffmpeg]));
        assert_eq!(pipelines(Heic, Jpg), Some(vec![Pipeline::Ffmpeg]));
    }

    #[test]
    fn routes_av() {
        assert_eq!(pipelines(Mp4, Mkv), Some(vec![Pipeline::Ffmpeg]));
        assert_eq!(pipelines(Mov, Mp3), Some(vec![Pipeline::Ffmpeg]));
        assert_eq!(pipelines(Mp4, Gif), Some(vec![Pipeline::Ffmpeg]));
        assert_eq!(pipelines(Mp4, Png), Some(vec![Pipeline::Ffmpeg])); // poster
        assert_eq!(pipelines(Flac, Mp3), Some(vec![Pipeline::Ffmpeg]));
    }

    #[test]
    fn routes_documents() {
        assert_eq!(pipelines(Docx, Pdf), Some(vec![Pipeline::LibreOffice]));
        assert_eq!(pipelines(Md, Epub), Some(vec![Pipeline::Pandoc]));
        assert_eq!(
            pipelines(Md, Pdf),
            Some(vec![Pipeline::Pandoc, Pipeline::LibreOffice])
        );
        assert_eq!(pipelines(Xlsx, Csv), Some(vec![Pipeline::LibreOffice]));
        assert_eq!(pipelines(Pptx, Pdf), Some(vec![Pipeline::LibreOffice]));
        assert_eq!(pipelines(Epub, Docx), Some(vec![Pipeline::Pandoc]));
    }

    #[test]
    fn routes_pdf() {
        assert_eq!(pipelines(Pdf, Txt), Some(vec![Pipeline::Poppler]));
        assert_eq!(pipelines(Pdf, Png), Some(vec![Pipeline::Poppler]));
        assert_eq!(pipelines(Pdf, Docx), Some(vec![Pipeline::PdfWord]));
        assert_eq!(
            pipelines(Pdf, Odt),
            Some(vec![Pipeline::PdfWord, Pipeline::LibreOffice])
        );
        assert_eq!(
            pipelines(Pdf, Md),
            Some(vec![Pipeline::PdfWord, Pipeline::Pandoc])
        );
    }

    #[test]
    fn routes_searchable_pdf() {
        // searchable pdf as a target
        assert_eq!(pipelines(Png, SearchablePdf), Some(vec![Pipeline::Ocr]));
        assert_eq!(pipelines(Pdf, SearchablePdf), Some(vec![Pipeline::OcrPdf]));
        // behaves like a pdf as a source
        assert_eq!(
            pipelines(SearchablePdf, Txt),
            Some(vec![Pipeline::Poppler])
        );
        assert_eq!(pipelines(SearchablePdf, SearchablePdf), None);
        // scans -> editable word
        assert_eq!(
            pipelines(Png, Docx),
            Some(vec![Pipeline::Ocr, Pipeline::Pandoc])
        );
    }

    #[test]
    fn routes_rtf_without_pandoc_reader() {
        // pandoc cannot READ rtf: everything routes through LibreOffice
        assert_eq!(pipelines(Rtf, Docx), Some(vec![Pipeline::LibreOffice]));
        assert_eq!(pipelines(Rtf, Pdf), Some(vec![Pipeline::LibreOffice]));
        assert_eq!(pipelines(Rtf, Txt), Some(vec![Pipeline::LibreOffice]));
        assert_eq!(
            pipelines(Rtf, Md),
            Some(vec![Pipeline::LibreOffice, Pipeline::Pandoc])
        );
    }

    #[test]
    fn same_format_reencode() {
        // plan() keeps refusing identity conversions…
        assert!(plan(Mp4, Mp4).is_none());
        assert!(plan(Png, Png).is_none());
        // …but re-encode exists where a quality/preset knob applies
        assert_eq!(
            crate::route::reencode_plan(Mp4).map(|p| p.steps[0].pipeline),
            Some(Pipeline::Ffmpeg)
        );
        assert_eq!(
            crate::route::reencode_plan(Mp3).map(|p| p.steps[0].pipeline),
            Some(Pipeline::Ffmpeg)
        );
        assert_eq!(
            crate::route::reencode_plan(Jpg).map(|p| p.steps[0].pipeline),
            Some(Pipeline::NativeImage)
        );
        assert!(crate::route::reencode_plan(Png).is_none());
        assert!(crate::route::reencode_plan(Pdf).is_none());
        // and the UI matrix lists the format itself as a target
        assert!(crate::route::targets_for(Mp4).contains(&Mp4));
        assert!(!crate::route::targets_for(Png).contains(&Png));
    }

    #[test]
    fn rejects_impossible() {
        assert!(plan(Mp3, Docx).is_none());
        assert!(plan(Png, Png).is_none());
        assert!(plan(Mp3, Mp4).is_none()); // v1: no waveform render
    }

    #[test]
    fn extension_roundtrip() {
        for f in crate::format::all_in_order() {
            // SearchablePdf is target-only and shares the .pdf extension
            if f == SearchablePdf {
                continue;
            }
            let ext = f.extension();
            assert_eq!(Format::from_extension(ext), Some(f), "roundtrip {ext}");
        }
        assert_eq!(Format::from_extension("pdf"), Some(Pdf));
        assert_eq!(Format::from_extension("spdf"), Some(SearchablePdf));
        assert_eq!(SearchablePdf.extension(), "pdf");
        assert_eq!(Format::from_extension("jpeg"), Some(Jpg));
        assert_eq!(Format::from_extension("yml"), Some(Yaml));
        assert_eq!(Format::from_extension("heif"), Some(Heic));
    }
}
