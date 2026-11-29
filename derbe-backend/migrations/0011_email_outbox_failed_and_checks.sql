-- A given-up email is marked failed explicitly. Previously the worker set attempt_count
-- to MAX_ATTEMPTS (6) to hide it, so attempt_count was both a counter and a status.
ALTER TABLE public.email_outbox ADD COLUMN failed_at timestamp with time zone;

-- Rows given up before this column existed.
UPDATE public.email_outbox
SET failed_at = now()
WHERE sent_at IS NULL AND attempt_count >= 6;

ALTER TABLE public.email_outbox
    ADD CONSTRAINT email_outbox_sent_or_failed CHECK (sent_at IS NULL OR failed_at IS NULL),
    ADD CONSTRAINT email_outbox_event_key_not_blank CHECK (btrim(event_key) <> ''),
    ADD CONSTRAINT email_outbox_recipient_not_blank CHECK (btrim(recipient) <> ''),
    ADD CONSTRAINT email_outbox_template_not_blank CHECK (btrim(template) <> ''),
    ADD CONSTRAINT email_outbox_payload_is_object CHECK (jsonb_typeof(payload) = 'object');

-- The worker only looks at rows that are neither sent nor failed.
DROP INDEX public.email_outbox_pending_idx;
CREATE INDEX email_outbox_pending_idx
    ON public.email_outbox (next_attempt_at, id)
    WHERE sent_at IS NULL AND failed_at IS NULL;