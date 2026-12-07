-- What each employee used of the assistant, one row per day (UTC). Enforces the daily limit.
CREATE TABLE public.agent_usage (
    employee_unid uuid NOT NULL REFERENCES public.employees (unid) ON DELETE CASCADE,
    day date NOT NULL,
    messages integer NOT NULL,
    input_tokens bigint NOT NULL DEFAULT 0,
    output_tokens bigint NOT NULL DEFAULT 0,
    cost_usd double precision NOT NULL DEFAULT 0,
    PRIMARY KEY (employee_unid, day)
);
