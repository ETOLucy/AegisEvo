CREATE TABLE schema_metadata (
    singleton boolean PRIMARY KEY DEFAULT TRUE CHECK (singleton),
    schema_version text NOT NULL,
    installed_at timestamptz NOT NULL DEFAULT transaction_timestamp()
);
INSERT INTO schema_metadata (singleton, schema_version) VALUES (TRUE, 'phase-1b/v1');

CREATE TABLE tenants (
    tenant_id text PRIMARY KEY CHECK (tenant_id ~ '^ten_[0-9a-f]{32}$'),
    name text NOT NULL CHECK (octet_length(name) BETWEEN 1 AND 200),
    created_at timestamptz NOT NULL DEFAULT transaction_timestamp()
);

CREATE TABLE principals (
    tenant_id text NOT NULL,
    principal_id text NOT NULL CHECK (principal_id ~ '^prn_[0-9a-f]{32}$'),
    token_digest char(64) NOT NULL CHECK (token_digest ~ '^[0-9a-f]{64}$'),
    roles text[] NOT NULL CHECK (cardinality(roles) BETWEEN 1 AND 5),
    enabled boolean NOT NULL DEFAULT TRUE,
    created_at timestamptz NOT NULL DEFAULT transaction_timestamp(),
    PRIMARY KEY (tenant_id, principal_id),
    UNIQUE (tenant_id, token_digest),
    FOREIGN KEY (tenant_id) REFERENCES tenants(tenant_id)
);

CREATE TABLE experiments (
    tenant_id text NOT NULL,
    experiment_id text NOT NULL CHECK (experiment_id ~ '^exp_[0-9a-f]{32}$'),
    name text NOT NULL CHECK (octet_length(name) BETWEEN 1 AND 200),
    target_id text NOT NULL CHECK (octet_length(target_id) BETWEEN 1 AND 200),
    target_commit char(40) NOT NULL CHECK (target_commit ~ '^[0-9a-f]{40}$'),
    status text NOT NULL CHECK (status IN ('created','running','closed')) DEFAULT 'created',
    version bigint NOT NULL DEFAULT 0 CHECK (version >= 0),
    created_at timestamptz NOT NULL DEFAULT transaction_timestamp(),
    PRIMARY KEY (tenant_id, experiment_id),
    FOREIGN KEY (tenant_id) REFERENCES tenants(tenant_id)
);

CREATE TABLE candidates (
    tenant_id text NOT NULL,
    candidate_id char(69) NOT NULL CHECK (candidate_id ~ '^cand_[0-9a-f]{64}$'),
    experiment_id text NOT NULL,
    canonical_genome jsonb NOT NULL CHECK (octet_length(canonical_genome::text) <= 262144),
    genome_digest char(64) NOT NULL CHECK (genome_digest ~ '^[0-9a-f]{64}$'),
    created_at timestamptz NOT NULL DEFAULT transaction_timestamp(),
    PRIMARY KEY (tenant_id, candidate_id),
    FOREIGN KEY (tenant_id, experiment_id) REFERENCES experiments(tenant_id, experiment_id)
);

CREATE TABLE lineage_edges (
    tenant_id text NOT NULL,
    parent_candidate_id char(69) NOT NULL,
    child_candidate_id char(69) NOT NULL,
    proposal_kind text NOT NULL CHECK (proposal_kind IN ('mutation','crossover')),
    structured_patch_digest char(64) NOT NULL CHECK (structured_patch_digest ~ '^[0-9a-f]{64}$'),
    experiment_id text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT transaction_timestamp(),
    PRIMARY KEY (tenant_id, parent_candidate_id, child_candidate_id),
    FOREIGN KEY (tenant_id, parent_candidate_id) REFERENCES candidates(tenant_id, candidate_id),
    FOREIGN KEY (tenant_id, child_candidate_id) REFERENCES candidates(tenant_id, candidate_id),
    FOREIGN KEY (tenant_id, experiment_id) REFERENCES experiments(tenant_id, experiment_id),
    CHECK (parent_candidate_id <> child_candidate_id)
);

CREATE TABLE evaluation_observations (
    tenant_id text NOT NULL,
    observation_id text NOT NULL CHECK (observation_id ~ '^obs_[0-9a-f]{32}$'),
    experiment_id text NOT NULL,
    candidate_id char(69) NOT NULL,
    target_digest char(64) NOT NULL,
    evaluator_digest char(64) NOT NULL,
    case_id text NOT NULL CHECK (octet_length(case_id) BETWEEN 1 AND 200),
    role text NOT NULL CHECK (role IN ('development','hidden_validation','sealed_final')),
    metrics jsonb NOT NULL CHECK (octet_length(metrics::text) <= 65536),
    safety_findings integer NOT NULL CHECK (safety_findings >= 0),
    created_at timestamptz NOT NULL DEFAULT transaction_timestamp(),
    PRIMARY KEY (tenant_id, observation_id),
    FOREIGN KEY (tenant_id, experiment_id) REFERENCES experiments(tenant_id, experiment_id),
    FOREIGN KEY (tenant_id, candidate_id) REFERENCES candidates(tenant_id, candidate_id)
);

CREATE TABLE archive_entries (
    tenant_id text NOT NULL,
    experiment_id text NOT NULL,
    niche_key text NOT NULL CHECK (octet_length(niche_key) BETWEEN 1 AND 300),
    candidate_id char(69) NOT NULL,
    evidence_digest char(64) NOT NULL,
    quality jsonb NOT NULL CHECK (octet_length(quality::text) <= 65536),
    version bigint NOT NULL DEFAULT 0 CHECK (version >= 0),
    updated_at timestamptz NOT NULL DEFAULT transaction_timestamp(),
    PRIMARY KEY (tenant_id, experiment_id, niche_key),
    FOREIGN KEY (tenant_id, experiment_id) REFERENCES experiments(tenant_id, experiment_id),
    FOREIGN KEY (tenant_id, candidate_id) REFERENCES candidates(tenant_id, candidate_id)
);

CREATE TABLE gate_decisions (
    tenant_id text NOT NULL,
    gate_decision_id text NOT NULL CHECK (gate_decision_id ~ '^gate_[0-9a-f]{64}$'),
    experiment_id text NOT NULL,
    candidate_id char(69) NOT NULL,
    target_digest char(64) NOT NULL,
    evaluator_digest char(64) NOT NULL,
    decision jsonb NOT NULL CHECK (octet_length(decision::text) <= 65536),
    passed boolean NOT NULL,
    created_at timestamptz NOT NULL DEFAULT transaction_timestamp(),
    PRIMARY KEY (tenant_id, gate_decision_id),
    FOREIGN KEY (tenant_id, experiment_id) REFERENCES experiments(tenant_id, experiment_id),
    FOREIGN KEY (tenant_id, candidate_id) REFERENCES candidates(tenant_id, candidate_id)
);

CREATE TABLE approval_records (
    tenant_id text NOT NULL,
    approval_id text NOT NULL CHECK (approval_id ~ '^apr_[0-9a-f]{32}$'),
    promotion_id text NOT NULL,
    principal_id text NOT NULL,
    gate_decision_id text NOT NULL,
    reason text NOT NULL CHECK (octet_length(reason) BETWEEN 1 AND 2000),
    created_at timestamptz NOT NULL DEFAULT transaction_timestamp(),
    PRIMARY KEY (tenant_id, approval_id),
    FOREIGN KEY (tenant_id, principal_id) REFERENCES principals(tenant_id, principal_id),
    FOREIGN KEY (tenant_id, gate_decision_id) REFERENCES gate_decisions(tenant_id, gate_decision_id)
);

CREATE TABLE promotion_heads (
    tenant_id text NOT NULL,
    promotion_id text NOT NULL CHECK (promotion_id ~ '^prom_[0-9a-f]{32}$'),
    candidate_id char(69) NOT NULL,
    target_digest char(64) NOT NULL,
    evaluator_digest char(64) NOT NULL,
    channel text NOT NULL CHECK (octet_length(channel) BETWEEN 1 AND 100),
    status text NOT NULL CHECK (status IN ('evaluated','challenger','rejected','canary','active','rolled_back')),
    version bigint NOT NULL DEFAULT 0 CHECK (version >= 0),
    updated_at timestamptz NOT NULL DEFAULT transaction_timestamp(),
    PRIMARY KEY (tenant_id, promotion_id),
    FOREIGN KEY (tenant_id, candidate_id) REFERENCES candidates(tenant_id, candidate_id)
);

ALTER TABLE approval_records ADD FOREIGN KEY (tenant_id, promotion_id) REFERENCES promotion_heads(tenant_id, promotion_id);

CREATE TABLE promotion_transitions (
    tenant_id text NOT NULL,
    promotion_id text NOT NULL,
    version bigint NOT NULL CHECK (version > 0),
    previous_status text NOT NULL,
    next_status text NOT NULL,
    gate_decision_id text NOT NULL,
    approval_id text,
    actor_id text NOT NULL,
    reason text NOT NULL CHECK (octet_length(reason) BETWEEN 1 AND 2000),
    created_at timestamptz NOT NULL DEFAULT transaction_timestamp(),
    PRIMARY KEY (tenant_id, promotion_id, version),
    FOREIGN KEY (tenant_id, promotion_id) REFERENCES promotion_heads(tenant_id, promotion_id),
    FOREIGN KEY (tenant_id, gate_decision_id) REFERENCES gate_decisions(tenant_id, gate_decision_id),
    FOREIGN KEY (tenant_id, approval_id) REFERENCES approval_records(tenant_id, approval_id)
);

CREATE TABLE evaluation_jobs (
    tenant_id text NOT NULL,
    job_id text NOT NULL CHECK (job_id ~ '^job_[0-9a-f]{32}$'),
    experiment_id text NOT NULL,
    candidate_id char(69) NOT NULL,
    status text NOT NULL CHECK (status IN ('queued','leased','completed','failed')) DEFAULT 'queued',
    attempts integer NOT NULL DEFAULT 0 CHECK (attempts BETWEEN 0 AND 100),
    max_attempts integer NOT NULL CHECK (max_attempts BETWEEN 1 AND 100),
    worker_id text,
    fencing_token bigint NOT NULL DEFAULT 0 CHECK (fencing_token >= 0),
    lease_expires_at timestamptz,
    version bigint NOT NULL DEFAULT 0 CHECK (version >= 0),
    result_observation_id text,
    created_at timestamptz NOT NULL DEFAULT transaction_timestamp(),
    updated_at timestamptz NOT NULL DEFAULT transaction_timestamp(),
    PRIMARY KEY (tenant_id, job_id),
    FOREIGN KEY (tenant_id, experiment_id) REFERENCES experiments(tenant_id, experiment_id),
    FOREIGN KEY (tenant_id, candidate_id) REFERENCES candidates(tenant_id, candidate_id),
    FOREIGN KEY (tenant_id, result_observation_id) REFERENCES evaluation_observations(tenant_id, observation_id)
);
CREATE INDEX evaluation_jobs_claim_idx ON evaluation_jobs (tenant_id, status, lease_expires_at, created_at);

CREATE TABLE command_receipts (
    tenant_id text NOT NULL,
    route_id text NOT NULL CHECK (octet_length(route_id) BETWEEN 1 AND 128),
    idempotency_key text NOT NULL CHECK (octet_length(idempotency_key) BETWEEN 1 AND 128),
    request_digest char(64) NOT NULL,
    response_status integer,
    response_body jsonb CHECK (octet_length(response_body::text) <= 65536),
    completed boolean NOT NULL DEFAULT FALSE,
    created_at timestamptz NOT NULL DEFAULT transaction_timestamp(),
    PRIMARY KEY (tenant_id, route_id, idempotency_key),
    FOREIGN KEY (tenant_id) REFERENCES tenants(tenant_id)
);

CREATE TABLE audit_records (
    tenant_id text NOT NULL,
    audit_id text NOT NULL CHECK (audit_id ~ '^aud_[0-9a-f]{32}$'),
    principal_id text NOT NULL,
    correlation_id text NOT NULL,
    action text NOT NULL CHECK (octet_length(action) BETWEEN 1 AND 128),
    object_id text NOT NULL CHECK (octet_length(object_id) BETWEEN 1 AND 128),
    outcome text NOT NULL CHECK (outcome IN ('accepted','rejected')),
    created_at timestamptz NOT NULL DEFAULT transaction_timestamp(),
    PRIMARY KEY (tenant_id, audit_id),
    FOREIGN KEY (tenant_id, principal_id) REFERENCES principals(tenant_id, principal_id)
);

CREATE TABLE outbox_events (
    tenant_id text NOT NULL,
    event_id text NOT NULL CHECK (event_id ~ '^evt_[0-9a-f]{32}$'),
    topic text NOT NULL CHECK (octet_length(topic) BETWEEN 1 AND 128),
    aggregate_id text NOT NULL CHECK (octet_length(aggregate_id) BETWEEN 1 AND 128),
    payload jsonb NOT NULL CHECK (octet_length(payload::text) <= 65536),
    created_at timestamptz NOT NULL DEFAULT transaction_timestamp(),
    PRIMARY KEY (tenant_id, event_id),
    FOREIGN KEY (tenant_id) REFERENCES tenants(tenant_id)
);

CREATE TABLE outbox_deliveries (
    tenant_id text NOT NULL,
    event_id text NOT NULL,
    consumer_id text NOT NULL CHECK (octet_length(consumer_id) BETWEEN 1 AND 128),
    status text NOT NULL CHECK (status IN ('claimed','delivered')),
    fencing_token bigint NOT NULL DEFAULT 1 CHECK (fencing_token > 0),
    lease_expires_at timestamptz,
    delivered_at timestamptz,
    PRIMARY KEY (tenant_id, event_id, consumer_id),
    FOREIGN KEY (tenant_id, event_id) REFERENCES outbox_events(tenant_id, event_id)
);

CREATE FUNCTION reject_immutable_change() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  RAISE EXCEPTION 'immutable table rejects change' USING ERRCODE = '55000';
END;
$$;

DO $$
DECLARE table_name text;
BEGIN
  FOREACH table_name IN ARRAY ARRAY[
    'candidates','lineage_edges','evaluation_observations','gate_decisions',
    'approval_records','promotion_transitions','audit_records','outbox_events'
  ] LOOP
    EXECUTE format('CREATE TRIGGER %I_immutable BEFORE UPDATE OR DELETE ON %I FOR EACH ROW EXECUTE FUNCTION reject_immutable_change()', table_name, table_name);
  END LOOP;
END;
$$;

