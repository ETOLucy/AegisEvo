DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'aegisevo_runtime') THEN
    CREATE ROLE aegisevo_runtime NOLOGIN;
  END IF;
END $$;

REVOKE CREATE ON SCHEMA public FROM PUBLIC;
GRANT USAGE ON SCHEMA public TO aegisevo_runtime;
GRANT SELECT, INSERT ON tenants, principals, candidates, lineage_edges,
  evaluation_observations, gate_decisions, approval_records, promotion_transitions,
  audit_records, outbox_events TO aegisevo_runtime;
GRANT SELECT, INSERT, UPDATE ON experiments, archive_entries, promotion_heads,
  evaluation_jobs, command_receipts, outbox_deliveries TO aegisevo_runtime;
REVOKE ALL ON schema_metadata FROM aegisevo_runtime;

