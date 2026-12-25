-- User reports for public roses.
--
-- Mini-program review and common sense both require a report channel for
-- user-generated public content. Reports land here for the admin inbox;
-- private roses are not reportable (they are not publicly visible).
CREATE TABLE rose_reports (
    id BIGSERIAL PRIMARY KEY,
    rose_id UUID NOT NULL REFERENCES roses(id) ON DELETE CASCADE,
    reporter_id UUID NOT NULL REFERENCES users(id),
    reason TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_rose_reports_rose_id ON rose_reports(rose_id);
CREATE INDEX idx_rose_reports_created_at ON rose_reports(created_at DESC);
