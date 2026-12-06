//! Leave request attachments: checked, then stored exactly as uploaded.

use std::{io::Cursor, time::Duration};

use derbe_core::{error::AppError, storage::MediaStore};
use image::{ImageFormat, ImageReader};
use lopdf::{Document, Object};
use uuid::Uuid;

pub const MAX_PER_REQUEST: i64 = 5;
pub const TOO_LARGE: &str = "Attachments can be up to 10 MB for a PDF, or 5 MB for an image.";
/// Long enough to load the file; short enough that a copied link soon stops working.
pub const LINK_LIFETIME: Duration = Duration::from_secs(5 * 60);

const MAX_PDF_BYTES: usize = 10 * 1024 * 1024;
const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;

/// Names of PDF features that run code (`JavaScript`, `JS`), start programs (`Launch`),
/// carry other files (`EmbeddedFile`, `EmbeddedFiles`, `FileAttachment`, `GoToE`,
/// `RichMedia`), use the scriptable XFA form format (`XFA`), or send data elsewhere
/// (`SubmitForm`, `ImportData`). Ordinary links (`URI`) and fillable forms are fine.
const ACTIVE_CONTENT: &[&[u8]] = &[
    b"JavaScript",
    b"JS",
    b"Launch",
    b"EmbeddedFile",
    b"EmbeddedFiles",
    b"FileAttachment",
    b"GoToE",
    b"RichMedia",
    b"XFA",
    b"SubmitForm",
    b"ImportData",
];

/// The raw-byte scan skips names shorter than this. Three letters like `/JS` turn up by
/// chance in large compressed images, and the parsed check finds the real ones anyway.
const SCAN_MIN_LEN: usize = 5;

const ACTIVE_PDF: &str = "This PDF contains scripts, embedded files or other active content, \
     so it can't be attached. Open it, choose Print, then Save as PDF, and attach that copy.";
const UNREADABLE_PDF: &str = "This PDF could not be read. Open it, choose Print, then Save as \
     PDF, and attach that copy.";
const ENCRYPTED_PDF: &str = "Encrypted or password-protected PDFs can't be attached. Open it, \
     choose Print, then Save as PDF, and attach that copy.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Pdf,
    Jpeg,
    Png,
    WebP,
}

impl Kind {
    pub fn content_type(self) -> &'static str {
        match self {
            Kind::Pdf => "application/pdf",
            Kind::Jpeg => "image/jpeg",
            Kind::Png => "image/png",
            Kind::WebP => "image/webp",
        }
    }
}

/// [`check`], run away from the async threads. Reading a large PDF takes a moment, and if a
/// malformed file made the parser panic, this turns the panic into a refusal instead.
pub async fn check_upload(bytes: Vec<u8>) -> Result<(Kind, Vec<u8>), AppError> {
    tokio::task::spawn_blocking(move || check(&bytes).map(|kind| (kind, bytes)))
        .await
        .map_err(|_| AppError::UnsupportedMediaType("The file could not be read.".to_owned()))?
}

/// Works out what the file is from its contents (never its name), checks its size, and
/// checks that it really is what it claims to be.
pub fn check(bytes: &[u8]) -> Result<Kind, AppError> {
    let kind = if bytes.starts_with(b"%PDF-") {
        Kind::Pdf
    } else {
        match image::guess_format(bytes) {
            Ok(ImageFormat::Jpeg) => Kind::Jpeg,
            Ok(ImageFormat::Png) => Kind::Png,
            Ok(ImageFormat::WebP) => Kind::WebP,
            _ => {
                return Err(AppError::UnsupportedMediaType(
                    "Attachments must be PDFs, or JPEG, PNG or WebP images.".to_owned(),
                ));
            }
        }
    };

    let (limit, message) = match kind {
        Kind::Pdf => (MAX_PDF_BYTES, "PDFs can be up to 10 MB."),
        _ => (MAX_IMAGE_BYTES, "Images can be up to 5 MB."),
    };
    if bytes.len() > limit {
        return Err(AppError::PayloadTooLarge(message.to_owned()));
    }

    match kind {
        Kind::Pdf => check_pdf(bytes)?,
        // The first bytes only say what an image claims to be. Reading its header proves
        // it really is one, without decoding the whole picture.
        _ => {
            ImageReader::new(Cursor::new(bytes))
                .with_guessed_format()
                .ok()
                .and_then(|reader| reader.into_dimensions().ok())
                .ok_or_else(|| {
                    AppError::ValidationFailed("The image could not be read.".to_owned())
                })?;
        }
    }
    Ok(kind)
}

/// Refuses any PDF that could do more than show its pages. Refusing, rather than removing
/// the parts, keeps files exactly as uploaded, so digital signatures stay valid. It also
/// means anything the check can't make sense of stays out, rather than getting through.
fn check_pdf(bytes: &[u8]) -> Result<(), AppError> {
    let refuse = |message: &str| Err(AppError::UnsupportedMediaType(message.to_owned()));

    // The raw bytes first. This finds the longer names wherever they are, including in
    // objects the parser below never reaches but a desktop reader repairing the file might.
    if mentions_active_content(bytes) {
        return refuse(ACTIVE_PDF);
    }

    // Then the parsed document, which also finds names written with `#` escapes
    // (`/J#61vaScript`) and objects packed into compressed object streams.
    let Ok(document) = Document::load_mem(bytes) else {
        return refuse(UNREADABLE_PDF);
    };
    // Refuse any encrypted file, even one lopdf could unlock without a password (an
    // "owner password" only limits printing or copying). Its contents are hidden from
    // anything that doesn't decrypt them first, and the uploader can make an open copy.
    // `is_encrypted()` covers files lopdf couldn't unlock. `encryption_state` covers files
    // it did unlock. The trailer's `/Encrypt` entry backs both up, in case lopdf drops one
    // of them after decrypting.
    if document.is_encrypted()
        || document.encryption_state.is_some()
        || document.trailer.get(b"Encrypt").is_ok()
    {
        return refuse(ENCRYPTED_PDF);
    }
    if document.get_pages().is_empty() {
        return refuse(UNREADABLE_PDF);
    }
    if hides_active_content(&document) {
        return refuse(ACTIVE_PDF);
    }
    Ok(())
}

fn is_active(name: &[u8]) -> bool {
    ACTIVE_CONTENT.contains(&name)
}

/// Looks for `/Name` tokens in the raw bytes, without parsing anything.
fn mentions_active_content(bytes: &[u8]) -> bool {
    bytes.split(|&byte| byte == b'/').skip(1).any(|after| {
        let end = after
            .iter()
            .position(|&byte| ends_name(byte))
            .unwrap_or(after.len());
        let name = &after[..end];
        name.len() >= SCAN_MIN_LEN && is_active(name)
    })
}

/// PDF whitespace and delimiters, which end a name.
fn ends_name(byte: u8) -> bool {
    byte.is_ascii_whitespace() || b"\0()<>[]{}/%".contains(&byte)
}

/// Every name in every object, both dictionary keys (`/JS`) and values (`/S /JavaScript`).
/// It uses a list rather than recursion, so a file nested thousands of levels deep can't
/// overflow the stack.
fn hides_active_content(document: &Document) -> bool {
    let mut pending: Vec<&Object> = document.objects.values().collect();
    while let Some(object) = pending.pop() {
        let dictionary = match object {
            Object::Name(name) => {
                if is_active(name) {
                    return true;
                }
                continue;
            }
            Object::Array(items) => {
                pending.extend(items);
                continue;
            }
            Object::Dictionary(dictionary) => dictionary,
            Object::Stream(stream) => &stream.dict,
            _ => continue,
        };
        for (key, value) in dictionary.iter() {
            if is_active(key) {
                return true;
            }
            pending.push(value);
        }
    }
    false
}

pub fn key(id: Uuid) -> String {
    format!("leave-attachments/{id}")
}

/// `inline` so the browser shows the file instead of saving it. The filename is given twice:
/// a plain-ASCII version for old browsers, and the exact name, encoded (RFC 6266).
pub fn content_disposition(filename: &str) -> String {
    let ascii: String = filename
        .chars()
        .map(|c| {
            if (c.is_ascii_graphic() || c == ' ') && c != '"' && c != '\\' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let encoded: String = filename
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect();
    format!("inline; filename=\"{ascii}\"; filename*=UTF-8''{encoded}")
}

pub async fn store(
    media: &MediaStore,
    id: Uuid,
    kind: Kind,
    filename: &str,
    bytes: Vec<u8>,
) -> Result<(), AppError> {
    media
        .put(
            &key(id),
            bytes,
            kind.content_type(),
            &content_disposition(filename),
        )
        .await?;
    Ok(())
}

/// Best effort, like profile pictures: a failure only leaves an unused file in the bucket.
pub async fn delete_file(media: &MediaStore, id: Uuid) {
    if let Err(error) = media.delete(&key(id)).await {
        tracing::warn!(%id, %error, "could not delete an attachment file");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{pdf, pdf_of_size, stream};
    use image::{DynamicImage, ImageBuffer, Rgba};

    fn png() -> Vec<u8> {
        let image = ImageBuffer::from_pixel(4, 4, Rgba([1u8, 2, 3, 255]));
        let mut bytes = Vec::new();
        DynamicImage::ImageRgba8(image)
            .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
            .unwrap();
        bytes
    }

    fn refused(bytes: &[u8]) -> bool {
        matches!(check(bytes), Err(AppError::UnsupportedMediaType(_)))
    }

    #[test]
    fn recognises_pdfs_and_images_by_their_contents() {
        assert_eq!(check(&pdf("", &[])).unwrap(), Kind::Pdf);
        assert_eq!(check(&png()).unwrap(), Kind::Png);
    }

    #[test]
    fn refuses_everything_else() {
        for bytes in [
            &b"<html><script>alert(1)</script></html>"[..],
            b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
            b"name,email\nEmma,emma@derbe.test",
            b"PK\x03\x04 a .docx is a zip file",
            b"\x00\x00\x00\x18ftypmp42 an mp4 video",
        ] {
            let error = check(bytes).unwrap_err();
            assert!(
                matches!(error, AppError::UnsupportedMediaType(_)),
                "{error:?}"
            );
        }
    }

    #[test]
    fn a_pdf_may_be_10_mb_but_an_image_only_5() {
        assert_eq!(check(&pdf_of_size(MAX_PDF_BYTES)).unwrap(), Kind::Pdf);
        assert!(matches!(
            check(&pdf_of_size(MAX_PDF_BYTES + 1)),
            Err(AppError::PayloadTooLarge(_))
        ));

        let mut image = png();
        image.resize(MAX_IMAGE_BYTES + 1, 0);
        assert!(matches!(check(&image), Err(AppError::PayloadTooLarge(_))));
    }

    #[test]
    fn something_that_only_starts_like_a_png_is_refused() {
        let error = check(b"\x89PNG\r\n\x1a\n but then nothing").unwrap_err();
        assert!(matches!(error, AppError::ValidationFailed(_)), "{error:?}");
    }

    #[test]
    fn ordinary_pdfs_with_links_and_forms_are_accepted() {
        for bytes in [
            pdf("", &[]),
            pdf(
                "",
                &["<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] \
                   /A << /S /URI /URI (https://derbe.app) >> >>"],
            ),
            pdf(
                "/AcroForm << /Fields [4 0 R] >>",
                &["<< /FT /Tx /T (Name) /V (Emma) >>"],
            ),
            // `/JS` inside a stream's data is just bytes, not a script.
            pdf("", &[&stream("", "q /JS 1 Tf Q")]),
        ] {
            assert_eq!(check(&bytes).unwrap(), Kind::Pdf);
        }
    }

    #[test]
    fn pdfs_that_can_run_code_launch_programs_or_carry_files_are_refused() {
        let cases = [
            (
                "a script that runs on opening",
                pdf("/OpenAction << /S /JavaScript /JS (app.alert(1)) >>", &[]),
            ),
            (
                // Only the parsed check can find these: the raw bytes never spell the names.
                "a script hidden behind escaped names",
                pdf(
                    "/OpenAction << /S /J#61vaScript /J#53 (app.alert(1)) >>",
                    &[],
                ),
            ),
            (
                "launching a program",
                pdf("/OpenAction << /S /Launch /F (calc.exe) >>", &[]),
            ),
            (
                "sending form data away",
                pdf(
                    "/OpenAction << /S /SubmitForm /F (https://evil.test) >>",
                    &[],
                ),
            ),
            (
                "an embedded file",
                pdf(
                    "/Names << /EmbeddedFiles 4 0 R >>",
                    &[
                        "<< /Names [(a.exe) 5 0 R] >>",
                        "<< /Type /Filespec /F (a.exe) /EF << /F 6 0 R >> >>",
                        &stream("/Type /EmbeddedFile", "MZ"),
                    ],
                ),
            ),
            (
                // `/XFA` is too short for the raw scan, so this is the parsed check too.
                "an XFA form",
                pdf(
                    "/AcroForm << /Fields [] /XFA 4 0 R >>",
                    &[&stream("", "<xdp/>")],
                ),
            ),
        ];
        for (what, bytes) in cases {
            assert!(refused(&bytes), "{what}");
        }
    }

    #[test]
    fn a_script_the_parser_would_not_reach_is_still_refused() {
        // After the end of the file, where a desktop reader repairing the file might find it.
        let mut bytes = pdf("", &[]);
        bytes.extend_from_slice(b"9 0 obj\n<< /S /JavaScript /JS (app.alert(1)) >>\nendobj\n");
        assert!(refused(&bytes));
    }

    #[test]
    fn a_pdf_that_cannot_be_read_is_refused() {
        assert!(refused(b"%PDF-1.7\nand then nothing a reader could use"));
    }

    // There's no test for encrypted PDFs. Building one by hand means writing out the
    // encryption itself: an MD5-derived key, then encrypting every string and stream
    // object by object. A fake `/Encrypt` entry wouldn't prove anything either:
    // lopdf might fail to load the file and refuse it as unreadable, so the test
    // would pass without ever reaching the encryption check.
    // The check relies on lopdf's encryption handling,
    // which lopdf's own decryption tests cover.

    #[test]
    fn content_disposition_keeps_the_name_safe_and_exact() {
        assert_eq!(
            content_disposition("Sick note \"final\" é.pdf"),
            "inline; filename=\"Sick note _final_ _.pdf\"; \
             filename*=UTF-8''Sick%20note%20%22final%22%20%C3%A9.pdf"
        );
    }
}
