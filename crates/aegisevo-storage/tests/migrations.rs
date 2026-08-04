#![cfg(feature = "postgres-integration")]

use sqlx::{PgPool, Row};

#[sqlx::test(migrations = "./migrations")]
async fn empty_database_reaches_exact_schema_version(pool: PgPool) {
    let version: String =
        sqlx::query_scalar("SELECT schema_version FROM schema_metadata WHERE singleton = TRUE")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(version, "phase-1b/v1");
}

#[sqlx::test(migrations = "./migrations")]
async fn every_tenant_owned_table_has_tenant_id(pool: PgPool) {
    let expected = [
        "principals",
        "experiments",
        "candidates",
        "lineage_edges",
        "evaluation_observations",
        "archive_entries",
        "gate_decisions",
        "approval_records",
        "promotion_heads",
        "promotion_transitions",
        "evaluation_jobs",
        "command_receipts",
        "audit_records",
        "outbox_events",
        "outbox_deliveries",
    ];
    for table in expected {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM information_schema.columns WHERE table_schema='public' AND table_name=$1 AND column_name='tenant_id')",
        )
        .bind(table)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert!(exists, "{table} is missing tenant_id");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn immutable_candidate_rows_reject_update_and_cross_tenant_links(pool: PgPool) {
    for tenant in [
        "ten_00000000000000000000000000000001",
        "ten_00000000000000000000000000000002",
    ] {
        sqlx::query("INSERT INTO tenants (tenant_id, name) VALUES ($1, $2)")
            .bind(tenant)
            .bind(tenant)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO experiments (tenant_id, experiment_id, name, target_id, target_commit, status) VALUES ($1,$2,'fixture','repoaegis-v1','10ffe7fe640e798a34b4d94f71063b1ca748f2e7','created')")
            .bind(tenant).bind(format!("exp_{}", &tenant[4..])).execute(&pool).await.unwrap();
    }
    let tenant = "ten_00000000000000000000000000000001";
    let candidate = format!("cand_{}", "a".repeat(64));
    sqlx::query("INSERT INTO candidates (tenant_id,candidate_id,experiment_id,canonical_genome,genome_digest) VALUES ($1,$2,$3,'{}'::jsonb,$4)")
        .bind(tenant).bind(&candidate).bind("exp_00000000000000000000000000000001").bind("a".repeat(64)).execute(&pool).await.unwrap();

    let update = sqlx::query(
        "UPDATE candidates SET genome_digest=$1 WHERE tenant_id=$2 AND candidate_id=$3",
    )
    .bind("b".repeat(64))
    .bind(tenant)
    .bind(&candidate)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        update.as_database_error().and_then(|e| e.code()).as_deref(),
        Some("55000")
    );

    let cross = sqlx::query("INSERT INTO lineage_edges (tenant_id,parent_candidate_id,child_candidate_id,proposal_kind,structured_patch_digest,experiment_id) VALUES ($1,$2,$3,'mutation',$4,$5)")
        .bind("ten_00000000000000000000000000000002").bind(&candidate).bind(format!("cand_{}", "b".repeat(64))).bind("c".repeat(64)).bind("exp_00000000000000000000000000000002").execute(&pool).await.unwrap_err();
    assert_eq!(
        cross.as_database_error().and_then(|e| e.code()).as_deref(),
        Some("23503")
    );

    let row =
        sqlx::query("SELECT genome_digest FROM candidates WHERE tenant_id=$1 AND candidate_id=$2")
            .bind(tenant)
            .bind(candidate)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(row.get::<String, _>(0), "a".repeat(64));
}
