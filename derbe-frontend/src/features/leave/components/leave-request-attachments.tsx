import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Trash2 } from "lucide-react";

import { addLeaveAttachment, leaveAttachmentUrl, removeLeaveAttachment } from "@/api";
import type { LeaveRequestDetailsResponse } from "@/bindings/LeaveRequestDetailsResponse";
import { ErrorAlert } from "@/components/query-message";
import { Button } from "@/components/ui/button";
import { formatFileSize, MAX_ATTACHMENTS } from "@/features/leave/attachments";
import {
  AttachmentChooser,
  AttachmentIcon,
} from "@/features/leave/components/attachment-chooser";
import { formatDate } from "@/lib/dates";
import { derbeKeys } from "@/query-keys";

/** The request's files: open them, and add or remove them while the request is undecided. */
export function LeaveRequestAttachments({
  request,
}: {
  request: LeaveRequestDetailsResponse;
}) {
  const queryClient = useQueryClient();
  const refresh = () =>
    queryClient.invalidateQueries({ queryKey: derbeKeys.leaveRequest(request.id) });

  const add = useMutation({
    mutationFn: async (files: File[]) => {
      // One at a time, so the server checks its limit of 5 against each file in turn.
      for (const file of files) {
        try {
          await addLeaveAttachment(request.id, file);
        } catch (error) {
          const reason = error instanceof Error ? error.message : "Upload failed.";
          throw new Error(`"${file.name}" wasn't attached. ${reason}`);
        }
      }
    },
    // Settled, not success: if the third of three files fails, the first two are attached.
    onSettled: refresh,
  });
  const remove = useMutation({
    mutationFn: (attachmentId: string) => removeLeaveAttachment(request.id, attachmentId),
    onSettled: refresh,
  });
  const busy = add.isPending || remove.isPending;
  const error = add.error ?? remove.error;
  const { attachments, can_change_attachments: canChange } = request;

  return (
    <section className="grid gap-2" aria-labelledby="attachments-heading">
      <h2 id="attachments-heading" className="text-sm text-muted-foreground">
        Attachments
      </h2>

      {attachments.length === 0 ? (
        !canChange && <p className="text-sm text-muted-foreground">None</p>
      ) : (
        <ul className="grid gap-2">
          {attachments.map((attachment) => (
            <li key={attachment.id} className="flex items-center gap-2 text-sm">
              <AttachmentIcon contentType={attachment.content_type} />
              <div className="grid min-w-0">
                <a
                  href={leaveAttachmentUrl(request.id, attachment.id)}
                  target="_blank"
                  rel="noopener noreferrer"
                  className="truncate font-medium underline-offset-4 hover:underline"
                >
                  {attachment.filename}
                </a>
                <span className="text-xs text-muted-foreground">
                  {formatFileSize(attachment.byte_size)} · Added by{" "}
                  {attachment.uploaded_by} on{" "}
                  {formatDate(attachment.uploaded_at.slice(0, 10))}
                </span>
              </div>
              {canChange && (
                <Button
                  type="button"
                  size="icon"
                  variant="ghost"
                  className="ml-auto size-8"
                  aria-label={`Remove ${attachment.filename}`}
                  disabled={busy}
                  onClick={() => {
                    add.reset();
                    remove.mutate(attachment.id);
                  }}
                >
                  <Trash2 />
                </Button>
              )}
            </li>
          ))}
        </ul>
      )}

      {canChange && (
        <AttachmentChooser
          remaining={MAX_ATTACHMENTS - attachments.length}
          disabled={busy}
          label={add.isPending ? "Uploading…" : "Add files"}
          onChoose={(files) => {
            remove.reset();
            add.mutate(files);
          }}
        />
      )}

      {error && <ErrorAlert error={error} />}
    </section>
  );
}
