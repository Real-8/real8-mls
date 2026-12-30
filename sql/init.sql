-- SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
-- SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
-- SPDX-FileCopyrightText: Copyright Contributors to the Real8:MLS
-- SPDX-License-Identifier: Apache-2.0

-- Real8:MLS - schema `mls`: the board metadata registry. Every board is a
-- row; resources, classes and fields hang beneath it.

CREATE SCHEMA IF NOT EXISTS mls;

CREATE TABLE IF NOT EXISTS mls.boards (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    env_id          UUID NOT NULL,
    code            TEXT NOT NULL,
    name            TEXT NOT NULL,
    feed_kind       TEXT NOT NULL CHECK (feed_kind IN ('rets','ddf')),
    feed_url        TEXT NOT NULL DEFAULT '',
    credential_ref  TEXT NOT NULL DEFAULT '',
    active          BOOLEAN NOT NULL DEFAULT false,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (env_id, code)
);

CREATE TABLE IF NOT EXISTS mls.resources (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    env_id          UUID NOT NULL,
    board_id        UUID NOT NULL REFERENCES mls.boards (id) ON DELETE CASCADE,
    code            TEXT NOT NULL,
    active          BOOLEAN NOT NULL DEFAULT true,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (env_id, board_id, code)
);

CREATE TABLE IF NOT EXISTS mls.classes (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    env_id          UUID NOT NULL,
    resource_id     UUID NOT NULL REFERENCES mls.resources (id) ON DELETE CASCADE,
    code            TEXT NOT NULL,
    active          BOOLEAN NOT NULL DEFAULT true,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (env_id, resource_id, code)
);

CREATE TABLE IF NOT EXISTS mls.fields (
    env_id          UUID NOT NULL,
    class_id        UUID NOT NULL REFERENCES mls.classes (id) ON DELETE CASCADE,
    system_name     TEXT NOT NULL,
    standard_name   TEXT NOT NULL DEFAULT '',
    visible_name    TEXT NOT NULL DEFAULT '',
    field_type      TEXT NOT NULL DEFAULT '',
    repeating       BOOLEAN NOT NULL DEFAULT false,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (env_id, class_id, system_name)
);

ALTER TABLE mls.boards ENABLE ROW LEVEL SECURITY;
ALTER TABLE mls.boards FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS mls_boards_tenant ON mls.boards;
CREATE POLICY mls_boards_tenant ON mls.boards
    USING (sentin8_context_initialized() AND env_id = sentin8_current_env_id())
    WITH CHECK (sentin8_context_initialized() AND env_id = sentin8_current_env_id());
ALTER TABLE mls.resources ENABLE ROW LEVEL SECURITY;
ALTER TABLE mls.resources FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS mls_resources_tenant ON mls.resources;
CREATE POLICY mls_resources_tenant ON mls.resources
    USING (sentin8_context_initialized() AND env_id = sentin8_current_env_id())
    WITH CHECK (sentin8_context_initialized() AND env_id = sentin8_current_env_id());
ALTER TABLE mls.classes ENABLE ROW LEVEL SECURITY;
ALTER TABLE mls.classes FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS mls_classes_tenant ON mls.classes;
CREATE POLICY mls_classes_tenant ON mls.classes
    USING (sentin8_context_initialized() AND env_id = sentin8_current_env_id())
    WITH CHECK (sentin8_context_initialized() AND env_id = sentin8_current_env_id());
ALTER TABLE mls.fields ENABLE ROW LEVEL SECURITY;
ALTER TABLE mls.fields FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS mls_fields_tenant ON mls.fields;
CREATE POLICY mls_fields_tenant ON mls.fields
    USING (sentin8_context_initialized() AND env_id = sentin8_current_env_id())
    WITH CHECK (sentin8_context_initialized() AND env_id = sentin8_current_env_id());


-- Local outbox (DBX producer path: written in the same transaction as the
-- domain change; the shell's relay drains it to Sentin8:Bus).
CREATE TABLE IF NOT EXISTS mls.outbox (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    env_id              UUID NOT NULL,
    event_type          TEXT NOT NULL,
    stream_family       TEXT NOT NULL,
    payload             JSONB NOT NULL,
    publisher_id_token  TEXT,
    publisher_subject   TEXT,
    relayed             BOOLEAN NOT NULL DEFAULT false,
    relayed_at          TIMESTAMPTZ,
    relay_attempts      INTEGER NOT NULL DEFAULT 0,
    next_retry_at       TIMESTAMPTZ,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_mls_outbox_unrelayed
    ON mls.outbox (created_at) WHERE relayed = false;
ALTER TABLE mls.outbox ENABLE ROW LEVEL SECURITY;
ALTER TABLE mls.outbox FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS mls_outbox_select ON mls.outbox;
CREATE POLICY mls_outbox_select ON mls.outbox FOR SELECT
    USING (sentin8_context_initialized() AND env_id = sentin8_current_env_id());
DROP POLICY IF EXISTS mls_outbox_insert ON mls.outbox;
CREATE POLICY mls_outbox_insert ON mls.outbox FOR INSERT
    WITH CHECK (sentin8_context_initialized() AND env_id = sentin8_current_env_id());
DROP POLICY IF EXISTS mls_outbox_update ON mls.outbox;
CREATE POLICY mls_outbox_update ON mls.outbox FOR UPDATE
    USING (sentin8_context_initialized() AND env_id = sentin8_current_env_id());

CREATE OR REPLACE FUNCTION mls.mls_notify_outbox() RETURNS TRIGGER
LANGUAGE plpgsql AS $fn$
BEGIN
    PERFORM pg_notify('mls_outbox_changed', '');
    RETURN NEW;
END;
$fn$;
DROP TRIGGER IF EXISTS mls_outbox_notify ON mls.outbox;
CREATE TRIGGER mls_outbox_notify AFTER INSERT ON mls.outbox
    FOR EACH ROW EXECUTE FUNCTION mls.mls_notify_outbox();

-- Local audit spill journal (pushed to Sentin8:Sys by the shell).
CREATE TABLE IF NOT EXISTS mls.audit_journal (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    env_id          UUID NOT NULL,
    action          TEXT NOT NULL,
    target_resource_type TEXT,
    target_resource_id    TEXT,
    actor_user_id   TEXT,
    actor_subject_type TEXT,
    severity        TEXT NOT NULL DEFAULT 'info',
    correlation_id  TEXT,
    before_state    JSONB,
    after_state     JSONB,
    details         JSONB,
    pushed          BOOLEAN NOT NULL DEFAULT false,
    pushed_at       TIMESTAMPTZ,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_mls_audit_journal_unpushed
    ON mls.audit_journal (created_at) WHERE pushed = false;
ALTER TABLE mls.audit_journal ENABLE ROW LEVEL SECURITY;
ALTER TABLE mls.audit_journal FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS mls_audit_journal_dml ON mls.audit_journal;
CREATE POLICY mls_audit_journal_dml ON mls.audit_journal
    USING (sentin8_context_initialized() AND env_id = sentin8_current_env_id())
    WITH CHECK (sentin8_context_initialized() AND env_id = sentin8_current_env_id());

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'real8_mls_service') THEN
        ALTER ROLE real8_mls_service SET search_path = mls, public;
        GRANT USAGE ON SCHEMA mls TO real8_mls_service;
        GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA mls TO real8_mls_service;
        GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA mls TO real8_mls_service;
    END IF;
END $$;
