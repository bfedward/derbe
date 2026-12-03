import { useMutation, useQueryClient } from "@tanstack/react-query";
import { ImageUp } from "lucide-react";
import { type ChangeEvent, type ReactNode, useRef, useState } from "react";
import { removeProfilePicture, setProfilePicture } from "@/api";
import { EmployeeAvatar } from "@/components/employee-avatar";
import { ErrorAlert } from "@/components/query-message";
import { Button } from "@/components/ui/button";
import { derbeKeys } from "@/query-keys";

const ACCEPTED_TYPES = ["image/jpeg", "image/png", "image/webp"];
const MAX_BYTES = 5 * 1024 * 1024;

type ProfilePictureEditorProps = {
  employeeUnid: string;
  firstName: string;
  lastName: string;
  pictureId: string | null;
  /** Shown beside the picture, above the buttons, such as the employee's name. */
  children?: ReactNode;
};

export function ProfilePictureEditor({
  employeeUnid,
  firstName,
  lastName,
  pictureId,
  children,
}: ProfilePictureEditorProps) {
  const queryClient = useQueryClient();
  const fileInput = useRef<HTMLInputElement>(null);
  const [choiceError, setChoiceError] = useState<string | null>(null);

  // Every employee query sits under derbeKeys.employees(): the profile, the list, the
  // details page. The current user is separate, for the sidebar.
  const refresh = () =>
    Promise.all([
      queryClient.invalidateQueries({ queryKey: derbeKeys.employees() }),
      queryClient.invalidateQueries({ queryKey: derbeKeys.currentUser() }),
    ]);

  const upload = useMutation({
    mutationFn: (file: File) => setProfilePicture(employeeUnid, file),
    onSuccess: refresh,
  });
  const remove = useMutation({
    mutationFn: () => removeProfilePicture(employeeUnid),
    onSuccess: refresh,
  });
  const busy = upload.isPending || remove.isPending;
  const error = upload.error ?? remove.error;

  function onFileChosen(event: ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0];
    // Clear the input, so choosing the same file again still counts as a change.
    event.target.value = "";
    if (!file) return;

    // Quick checks before uploading. The server checks again, from the file's contents.
    if (!ACCEPTED_TYPES.includes(file.type)) {
      setChoiceError("Choose a JPEG, PNG or WebP image.");
      return;
    }
    if (file.size > MAX_BYTES) {
      setChoiceError("Profile pictures can be up to 5 MB.");
      return;
    }
    setChoiceError(null);
    remove.reset();
    upload.mutate(file);
  }

  return (
    <div className="flex items-center gap-4">
      <EmployeeAvatar
        firstName={firstName}
        lastName={lastName}
        pictureId={pictureId}
        size="large"
        className="size-20"
        fallbackClassName="text-xl"
      />
      <div className="grid gap-2">
        {children}
        <div className="flex flex-wrap gap-2">
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={busy}
            onClick={() => fileInput.current?.click()}
          >
            <ImageUp />
            {upload.isPending
              ? "Uploading…"
              : pictureId
                ? "Change picture"
                : "Add picture"}
          </Button>
          {pictureId && (
            <Button
              type="button"
              variant="ghost"
              size="sm"
              disabled={busy}
              onClick={() => {
                setChoiceError(null);
                upload.reset();
                remove.mutate();
              }}
            >
              {remove.isPending ? "Removing…" : "Remove"}
            </Button>
          )}
        </div>
        <p className="text-xs text-muted-foreground">JPEG, PNG or WebP, up to 5 MB.</p>
        <input
          ref={fileInput}
          type="file"
          accept={ACCEPTED_TYPES.join(",")}
          className="hidden"
          onChange={onFileChosen}
        />
        {choiceError && (
          <p role="alert" className="text-sm text-destructive">
            {choiceError}
          </p>
        )}
        {error && <ErrorAlert error={error} />}
      </div>
    </div>
  );
}
