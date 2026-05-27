use std::io::Read;
use std::path::Path;

use anyhow::{Context, Result};
use quick_xml::events::Event;

/// Convert a document to plain text. Supports PDF, DOCX, HTML, XLSX, PPTX, TXT, MD, CSV, TSV.
pub fn convert_to_text(path: &Path) -> Result<String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    match ext.as_str() {
        "pdf" => convert_pdf(path),
        "docx" => convert_docx(path),
        "html" | "htm" => convert_html(path),
        "xlsx" | "xls" => convert_xlsx(path),
        "pptx" => convert_pptx(path),
        "md" | "txt" | "csv" | "tsv" | "rtf" => {
            std::fs::read_to_string(path).context("failed to read text file")
        }
        _ => anyhow::bail!("unsupported format: .{}", ext),
    }
}

/// Extract text from PDF using pdf-extract.
fn convert_pdf(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path).context("failed to read PDF")?;
    let text = pdf_extract::extract_text_from_mem(&bytes)
        .map_err(|e| anyhow::anyhow!("PDF extraction failed: {}", e))?;
    Ok(text)
}

/// Extract text from DOCX by parsing the ZIP XML.
fn convert_docx(path: &Path) -> Result<String> {
    let file = std::fs::File::open(path).context("failed to open DOCX")?;
    let mut archive = zip::ZipArchive::new(file).context("failed to read DOCX archive")?;
    let mut text = String::new();

    if let Ok(mut doc) = archive.by_name("word/document.xml") {
        let mut xml = String::new();
        doc.read_to_string(&mut xml)?;
        let mut reader = quick_xml::Reader::from_str(&xml);
        let mut buf = Vec::new();
        let mut in_t = false;
        loop {
            match reader.read_event_into(&mut buf) {
                Ok(Event::Start(ref e)) => {
                    let name = e.name().as_ref().to_vec();
                    let name = std::str::from_utf8(&name).unwrap_or("");
                    if name == "w:t" || name.ends_with(":t") {
                        in_t = true;
                    }
                }
                Ok(Event::Text(e)) if in_t => {
                    if let Ok(s) = e.unescape() {
                        text.push_str(&s);
                    }
                }
                Ok(Event::End(ref e)) => {
                    let name = e.name().as_ref().to_vec();
                    let name = std::str::from_utf8(&name).unwrap_or("");
                    if name == "w:t" || name.ends_with(":t") {
                        in_t = false;
                    }
                    if name == "w:p" || name.ends_with(":p") {
                        text.push('\n');
                    }
                }
                Ok(Event::Eof) => break,
                Err(_) => break,
                _ => {}
            }
            buf.clear();
        }
    }
    Ok(text)
}

/// Extract text from HTML using scraper.
fn convert_html(path: &Path) -> Result<String> {
    let html = std::fs::read_to_string(path).context("failed to read HTML")?;
    let doc = scraper::Html::parse_document(&html);
    let selector =
        scraper::Selector::parse("body, p, div, h1, h2, h3, h4, h5, h6, li, td, th, span")
            .map_err(|e| anyhow::anyhow!("invalid selector: {}", e))?;
    let mut text = String::new();
    for element in doc.select(&selector) {
        let t = element.text().collect::<Vec<_>>().join(" ");
        if !t.trim().is_empty() {
            text.push_str(&t);
            text.push('\n');
        }
    }
    Ok(text)
}

/// Extract text from XLSX by parsing shared strings and sheet data.
fn convert_xlsx(path: &Path) -> Result<String> {
    let file = std::fs::File::open(path).context("failed to open XLSX")?;
    let mut archive = zip::ZipArchive::new(file).context("failed to read XLSX archive")?;
    let mut text = String::new();

    // Read shared strings
    let mut shared_strings: Vec<String> = Vec::new();
    if let Ok(mut ss) = archive.by_name("xl/sharedStrings.xml") {
        let mut xml = String::new();
        ss.read_to_string(&mut xml)?;
        let mut reader = quick_xml::Reader::from_str(&xml);
        let mut buf = Vec::new();
        let mut in_t = false;
        let mut current = String::new();
        loop {
            match reader.read_event_into(&mut buf) {
                Ok(Event::Start(ref e)) => {
                    let name_bytes = e.name().as_ref().to_vec();
                    let name = std::str::from_utf8(&name_bytes).unwrap_or("");
                    if name == "si" {
                        current.clear();
                    }
                    if name == "t" {
                        in_t = true;
                    }
                }
                Ok(Event::Text(e)) if in_t => {
                    if let Ok(s) = e.unescape() {
                        current.push_str(&s);
                    }
                }
                Ok(Event::End(ref e)) => {
                    let name_bytes = e.name().as_ref().to_vec();
                    let name = std::str::from_utf8(&name_bytes).unwrap_or("");
                    if name == "t" {
                        in_t = false;
                    }
                    if name == "si" {
                        shared_strings.push(current.clone());
                    }
                }
                Ok(Event::Eof) => break,
                Err(_) => break,
                _ => {}
            }
            buf.clear();
        }
    }

    // Read sheets
    for i in 1.. {
        let name = format!("xl/worksheets/sheet{}.xml", i);
        if let Ok(mut sheet) = archive.by_name(&name) {
            let mut xml = String::new();
            sheet.read_to_string(&mut xml)?;
            let mut reader = quick_xml::Reader::from_str(&xml);
            let mut buf = Vec::new();
            let mut in_row = false;
            loop {
                match reader.read_event_into(&mut buf) {
                    Ok(Event::Start(ref e)) => {
                        let name_bytes = e.name().as_ref().to_vec();
                        let name = std::str::from_utf8(&name_bytes).unwrap_or("");
                        if name == "row" || name.ends_with(":row") {
                            in_row = true;
                        }
                    }
                    Ok(Event::Text(e)) if in_row => {
                        if let Ok(s) = e.unescape() {
                            text.push_str(&s);
                            text.push('\t');
                        }
                    }
                    Ok(Event::End(ref e)) => {
                        let name_bytes = e.name().as_ref().to_vec();
                        let name = std::str::from_utf8(&name_bytes).unwrap_or("");
                        if name == "row" || name.ends_with(":row") {
                            text.push('\n');
                            in_row = false;
                        }
                    }
                    Ok(Event::Eof) => break,
                    Err(_) => break,
                    _ => {}
                }
                buf.clear();
            }
        } else {
            break;
        }
    }
    Ok(text)
}

/// Extract text from PPTX by parsing slide XML.
fn convert_pptx(path: &Path) -> Result<String> {
    let file = std::fs::File::open(path).context("failed to open PPTX")?;
    let mut archive = zip::ZipArchive::new(file).context("failed to read PPTX archive")?;
    let mut text = String::new();

    for i in 1.. {
        let name = format!("ppt/slides/slide{}.xml", i);
        if let Ok(mut slide) = archive.by_name(&name) {
            let mut xml = String::new();
            slide.read_to_string(&mut xml)?;
            let mut reader = quick_xml::Reader::from_str(&xml);
            let mut buf = Vec::new();
            let mut in_t = false;
            loop {
                match reader.read_event_into(&mut buf) {
                    Ok(Event::Start(ref e)) => {
                        let name_bytes = e.name().as_ref().to_vec();
                        let name = std::str::from_utf8(&name_bytes).unwrap_or("");
                        if name == "t" {
                            in_t = true;
                        }
                    }
                    Ok(Event::Text(e)) if in_t => {
                        if let Ok(s) = e.unescape() {
                            text.push_str(&s);
                        }
                    }
                    Ok(Event::End(ref e)) => {
                        let name_bytes = e.name().as_ref().to_vec();
                        let name = std::str::from_utf8(&name_bytes).unwrap_or("");
                        if name == "t" {
                            in_t = false;
                        }
                        if name == "p" {
                            text.push('\n');
                        }
                    }
                    Ok(Event::Eof) => break,
                    Err(_) => break,
                    _ => {}
                }
                buf.clear();
            }
            text.push_str("\n---\n");
        } else {
            break;
        }
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_convert_txt() {
        let dir = std::env::temp_dir().join("cloudsafe_test_converter");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test.txt");
        std::fs::write(&path, "hello world").unwrap();
        let text = convert_to_text(&path).unwrap();
        assert_eq!(text.trim(), "hello world");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn test_convert_md() {
        let dir = std::env::temp_dir().join("cloudsafe_test_converter_md");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test.md");
        std::fs::write(&path, "# Title\n\ncontent").unwrap();
        let text = convert_to_text(&path).unwrap();
        assert!(text.contains("Title"));
        assert!(text.contains("content"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn test_unsupported_format() {
        let dir = std::env::temp_dir().join("cloudsafe_test_converter_unsup");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test.xyz");
        std::fs::write(&path, "test").unwrap();
        assert!(convert_to_text(&path).is_err());
        std::fs::remove_dir_all(dir).ok();
    }
}
