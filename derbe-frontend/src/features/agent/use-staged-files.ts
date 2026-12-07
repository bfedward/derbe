import { useState } from "react";
import { MAX_ATTACHMENTS, selectAttachments } from "@/features/leave/attachments";

export interface StagedFile {
  id: string;
  file: File;
}

/** Files waiting in the chat, to be attached to the next request the user confirms. */
export function useStagedFiles() {
  const [files, setFiles] = useState<StagedFile[]>([]);
  const [problems, setProblems] = useState<string[]>([]);

  function add(chosen: File[]) {
    if (chosen.length === 0) return;
    const selection = selectAttachments(chosen, MAX_ATTACHMENTS - files.length);
    setProblems(selection.problems);
    const added = selection.accepted.map((file) => ({ id: crypto.randomUUID(), file }));
    setFiles((current) => [...current, ...added]);
  }

  /** Files added while others were uploading stay for the next request. */
  function remove(ids: string[]) {
    setProblems([]);
    setFiles((current) => current.filter(({ id }) => !ids.includes(id)));
  }

  function clear() {
    setFiles([]);
    setProblems([]);
  }

  return { files, problems, add, remove, clear };
}
