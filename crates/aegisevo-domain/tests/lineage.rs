use std::collections::BTreeSet;

use aegisevo_domain::{CandidateRecord, DomainError, LineageDag, LineageEdge, ProposalKind};
use proptest::prelude::*;

fn fixture_record(candidate_id: &str, genome_digest: &str) -> CandidateRecord {
    CandidateRecord {
        candidate_id: candidate_id.to_owned(),
        genome_digest: genome_digest.to_owned(),
        genome_schema_version: "1".to_owned(),
        target_pack_id: "repoaegis-v1".to_owned(),
        experiment_id: "experiment-phase-1a".to_owned(),
        created_at_workflow_ms: 1_000,
    }
}

fn fixture_edge(parent: &str, child: &str, proposal_kind: ProposalKind) -> LineageEdge {
    LineageEdge {
        parent_candidate_id: parent.to_owned(),
        child_candidate_id: child.to_owned(),
        proposal_kind,
        structured_patch_digest: format!("patch_{parent}_{child}"),
        proposer_version: "fixture-mutator/1.0.0".to_owned(),
        experiment_id: "experiment-phase-1a".to_owned(),
        created_at_workflow_ms: 1_001,
    }
}

fn fixture_two_seed_dag() -> LineageDag {
    let mut dag = LineageDag::default();
    dag.insert_candidate(fixture_record("cand_a", "digest_a"), &[])
        .expect("first seed should insert");
    dag.insert_candidate(fixture_record("cand_b", "digest_b"), &[])
        .expect("second seed should insert");
    dag
}

#[test]
fn lineage_rejects_replacing_an_existing_candidate() {
    let mut dag = LineageDag::default();
    dag.insert_candidate(fixture_record("cand_a", "digest_a"), &[])
        .expect("seed should insert");

    let error = dag
        .insert_candidate(fixture_record("cand_a", "digest_b"), &[])
        .expect_err("an existing candidate must remain immutable");

    assert_eq!(
        error,
        DomainError::CandidateAlreadyExists("cand_a".to_owned())
    );
}

#[test]
fn lineage_rejects_a_self_cycle() {
    let mut dag = LineageDag::default();

    let error = dag
        .insert_candidate(
            fixture_record("cand_a", "digest_a"),
            &[fixture_edge("cand_a", "cand_a", ProposalKind::Mutation)],
        )
        .expect_err("a candidate cannot be its own parent");

    assert_eq!(error, DomainError::LineageCycle);
}

#[test]
fn lineage_rejects_a_missing_parent_without_partial_insertion() {
    let mut dag = LineageDag::default();

    let error = dag
        .insert_candidate(
            fixture_record("cand_child", "digest_child"),
            &[fixture_edge(
                "cand_missing",
                "cand_child",
                ProposalKind::Mutation,
            )],
        )
        .expect_err("every lineage parent must already exist");

    assert_eq!(
        error,
        DomainError::CandidateNotFound("cand_missing".to_owned())
    );
    assert_eq!(
        dag.ancestors("cand_child"),
        Err(DomainError::CandidateNotFound("cand_child".to_owned()))
    );
}

#[test]
fn crossover_rejects_duplicate_parent_edges() {
    let mut dag = fixture_two_seed_dag();

    let error = dag
        .insert_candidate(
            fixture_record("cand_child", "digest_child"),
            &[
                fixture_edge("cand_a", "cand_child", ProposalKind::Crossover),
                fixture_edge("cand_a", "cand_child", ProposalKind::Crossover),
            ],
        )
        .expect_err("crossover parents must be distinct");

    assert_eq!(
        error,
        DomainError::DuplicateLineageParent("cand_a".to_owned())
    );
}

#[test]
fn crossover_records_two_parent_edges() {
    let mut dag = fixture_two_seed_dag();

    dag.insert_candidate(
        fixture_record("cand_child", "digest_child"),
        &[
            fixture_edge("cand_a", "cand_child", ProposalKind::Crossover),
            fixture_edge("cand_b", "cand_child", ProposalKind::Crossover),
        ],
    )
    .expect("valid crossover should insert");

    assert_eq!(
        dag.ancestors("cand_child")
            .expect("inserted child should have ancestors"),
        BTreeSet::from(["cand_a".to_owned(), "cand_b".to_owned()])
    );
    assert_eq!(
        dag.children("cand_a")
            .expect("inserted parent should have children"),
        BTreeSet::from(["cand_child".to_owned()])
    );
}

proptest! {
    #[test]
    fn accepted_insertions_remain_acyclic(
        parent_indexes in prop::collection::vec(0usize..32, 1..32)
    ) {
        let mut dag = LineageDag::default();
        dag.insert_candidate(fixture_record("cand_0", "digest_0"), &[])
            .expect("seed should insert");

        for (child_index, requested_parent) in parent_indexes.into_iter().enumerate() {
            let child_index = child_index + 1;
            let parent_index = requested_parent % child_index;
            let child = format!("cand_{child_index}");
            let parent = format!("cand_{parent_index}");
            dag.insert_candidate(
                fixture_record(&child, &format!("digest_{child_index}")),
                &[fixture_edge(&parent, &child, ProposalKind::Mutation)],
            )
            .expect("edge from an existing parent should insert");

            prop_assert!(
                !dag.ancestors(&child)
                    .expect("inserted candidate should be queryable")
                    .contains(&child)
            );
        }
    }
}
