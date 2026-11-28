-- One-use links sent to employees, e.g. to set their first password.
-- Only a SHA-256 hash of each token is stored.
CREATE TABLE public.employee_tokens (
    id               bigserial                   NOT NULL,
    employee_unid    uuid                        NOT NULL,
    purpose          text                        NOT NULL,
    token_hash       text                        NOT NULL,
    expires_at       timestamp with time zone    NOT NULL,
    used_at          timestamp with time zone,
    created_at       timestamp with time zone    DEFAULT now() NOT NULL,
    CONSTRAINT employee_tokens_pkey PRIMARY KEY (id),
    CONSTRAINT employee_tokens_token_hash_key UNIQUE (token_hash),
    CONSTRAINT employee_tokens_purpose_check CHECK (purpose IN ('set_password')),
    CONSTRAINT fk_employee_tokens_employee_unid FOREIGN KEY (employee_unid) REFERENCES public.employees(unid)
);

-- A new employee has no password until they follow their invitation link.
ALTER TABLE public.employees ALTER COLUMN password DROP NOT NULL;