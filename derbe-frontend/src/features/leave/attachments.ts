export const MAX_ATTACHMENTS = 5;

const MB = 1024 * 1024;
const PDF = "application/pdf";
const IMAGE_TYPES = ["image/jpeg", "image/png", "image/webp"];

/** For the file input's `accept`: the file picker only offers these. */
export const ACCEPTED_ATTACHMENT_TYPES = [PDF, ...IMAGE_TYPES].join(",");

export const ATTACHMENT_HINT = `PDFs up to 10 MB, or JPEG, PNG or WebP images up to 5 MB. Up to ${MAX_ATTACHMENTS} files.`;

/**
 * A quick check before uploading, so people find out straight away. The server checks
 * again, from the file's contents, and is the check that counts.
 */
export function attachmentProblem(file: File): string | null {
  if (file.type === PDF) {
    return file.size > 10 * MB ? `"${file.name}" is over 10 MB.` : null;
  }
  if (IMAGE_TYPES.includes(file.type)) {
    return file.size > 5 * MB
      ? `"${file.name}" is over 5 MB. Images can be up to 5 MB.`
      : null;
  }
  return `"${file.name}" isn't a PDF, or a JPEG, PNG or WebP image.`;
}

/** The files that can be added to a request with room for `room` more, and why not the rest. */
export function selectAttachments(chosen: File[], room: number) {
  const problems: string[] = [];
  const accepted: File[] = [];
  for (const file of chosen) {
    const problem = attachmentProblem(file);
    if (problem) {
      problems.push(problem);
    } else {
      accepted.push(file);
    }
  }
  const skipped = accepted.length - Math.max(room, 0);
  if (skipped > 0) {
    problems.push(
      `A leave request can have up to ${MAX_ATTACHMENTS} files, so ${
        skipped === 1 ? "1 file wasn't" : `${skipped} files weren't`
      } added.`,
    );
  }
  // Two files with the same problem and name would give the same message twice.
  return {
    accepted: accepted.slice(0, Math.max(room, 0)),
    problems: [...new Set(problems)],
  };
}

export function formatFileSize(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < MB) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / MB).toFixed(1)} MB`;
}
