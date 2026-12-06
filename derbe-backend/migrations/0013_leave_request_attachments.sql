-- Which files belong to which leave request. The file's details are in media_files.
CREATE TABLE public.leave_request_attachments (
    media_file_id uuid PRIMARY KEY REFERENCES public.media_files (id) ON DELETE CASCADE,
    leave_request_id integer NOT NULL REFERENCES public.leave_requests (id) ON DELETE CASCADE
);

CREATE INDEX leave_request_attachments_request_idx
    ON public.leave_request_attachments (leave_request_id);