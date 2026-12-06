//! Small, valid PDFs for tests. They're written by hand so a test controls every byte,
//! including things a PDF library would tidy away, such as `#` escapes in names.

/// One empty page. `catalog` is added inside the document catalog, and `objects` become
/// objects 4, 5, 6 and so on, so the catalog can refer to them as `4 0 R`.
pub fn pdf(catalog: &str, objects: &[&str]) -> Vec<u8> {
    build(catalog, objects, 0)
}

/// An ordinary one-page PDF of exactly `size` bytes, padded with a comment.
pub fn pdf_of_size(size: usize) -> Vec<u8> {
    let mut padding = size.saturating_sub(pdf("", &[]).len());
    // The padding moves the cross-reference table, and its offset is written in the file,
    // so the length can shift by a digit. A couple of passes settle it.
    for _ in 0..4 {
        let bytes = build("", &[], padding);
        if bytes.len() == size {
            return bytes;
        }
        padding = (padding + size)
            .checked_sub(bytes.len())
            .expect("too small for a PDF");
    }
    panic!("could not make a {size}-byte PDF");
}

/// A stream object with the right `/Length`.
pub fn stream(dictionary: &str, data: &str) -> String {
    format!(
        "<< {dictionary} /Length {} >>\nstream\n{data}\nendstream",
        data.len()
    )
}

fn build(catalog: &str, objects: &[&str], padding: usize) -> Vec<u8> {
    let catalog = format!("<< /Type /Catalog /Pages 2 0 R {catalog} >>");
    let all = [
        catalog.as_str(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
    ]
    .into_iter()
    .chain(objects.iter().copied());

    let mut out = b"%PDF-1.7\n%".to_vec();
    out.resize(out.len() + padding, b'x');
    out.push(b'\n');

    let mut offsets = Vec::new();
    for (number, body) in (1..).zip(all) {
        offsets.push(out.len());
        out.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
    }

    let xref = out.len();
    let size = offsets.len() + 1;
    out.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}
