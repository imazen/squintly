-- HDR display qualification metadata recorded per session.
--
-- `dynamic_range_high` alone (captured via CSS media query since 0001_init.sql)
-- is only a browser capability hint, not proof of a qualified HDR display
-- condition (see docs/HDR-FEASIBILITY.md and docs/STUDY_READINESS_2026-09-15.md).
-- Studies with `requires_hdr = true` hard-gate session creation and trial
-- serving on BOTH `dynamic_range_high = 1` AND `hdr_qualified = 1`, with the
-- pre-session qualification receipt preserved in `hdr_qual_json`.
ALTER TABLE sessions ADD COLUMN hdr_qualified INTEGER NOT NULL DEFAULT 0;
ALTER TABLE sessions ADD COLUMN hdr_qual_json TEXT;
