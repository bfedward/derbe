-- One row per stored file. The bytes live in object storage; this row records what the
-- file is and who uploaded it. Keys in the bucket are built from the id.
CREATE TABLE public.media_files (
    id uuid PRIMARY KEY,
    purpose text NOT NULL CHECK (purpose IN ('profile_picture', 'leave_attachment')),
    content_type text NOT NULL CHECK (btrim(content_type) <> ''),
    byte_size integer NOT NULL CHECK (byte_size > 0),
    original_filename text NOT NULL,
    uploaded_by uuid NOT NULL REFERENCES public.employees (unid),
    created_at timestamp with time zone NOT NULL DEFAULT now()
);

ALTER TABLE public.employees
    ADD COLUMN profile_picture_id uuid REFERENCES public.media_files (id) ON DELETE SET NULL;