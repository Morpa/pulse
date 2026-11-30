CREATE TABLE monitors (
    id BIGSERIAL PRIMARY KEY,
    url TEXT NOT NULL UNIQUE,
    is_up BOOLEAN,
    status_code INTEGER,
    response_ms INTEGER,
    last_checked_at TIMESTAMPTZ,

    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
)
