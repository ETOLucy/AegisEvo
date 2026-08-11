mod archive;
mod baseline_qualification;
mod canonical;
mod demo;
mod error;
mod evidence_chain;
mod experiment_arm;
mod frozen_protocol;
mod genome;
mod harness_search;
mod lineage;
mod patch;
mod pathology;
mod promotion;
mod report;
mod search_pool;
mod statistics;
mod target_pack;

pub use archive::{
    AdmissionDecision, ArchiveNicheKey, ArchivePolicy, EvaluationEvidence, QualityArchive,
    QualityVector,
};
pub use baseline_qualification::BaselineQualificationV1;
pub use canonical::{candidate_id, canonical_json};
pub use demo::{DemoReport, demo_report_digest, run_fixture_experiment};
pub use error::DomainError;
pub use evidence_chain::EvidenceChainV1;
pub use experiment_arm::{
    ExperimentArm, ExperimentAssignment, ExperimentBudget, ExperimentPlan, ExperimentStage,
};
pub use frozen_protocol::{FrozenProtocolInputV1, FrozenProtocolV1, FrozenRunV1};
pub use genome::{CandidateGenomeV1, TargetContractV1};
pub use harness_search::{
    AllocationDecision, EliminationDecision, HarnessGene, PathologyChildProvenance,
    SearchCandidate, SearchDecision, SearchObservation, apply_pathology_patch, mutation_target,
    successive_halving,
};
pub use lineage::{CandidateRecord, LineageDag, LineageEdge};
pub use patch::{ProposalKind, StructuredPatchV1, apply_structured_patch};
pub use pathology::{FailurePathologyV1, FailureWhereV1, FailureWhyV1, primary_pathology};
pub use promotion::{
    PromotionRecord, PromotionStatus, PromotionTransition, PromotionTransitionEvidence,
};
pub use report::{
    ArmReportV1, ComparativeReportV1, ReportInputV1, ReportObservationV1, ReportUsageV1,
};
pub use search_pool::{
    PreparedSearchCandidate, PreparedSearchPool, SearchPoolInputV1, SearchProposalV1,
    prepare_search_pool,
};
pub use statistics::{
    AdjustedComparison, BootstrapConfig, PairwiseDecision, RawComparison, clopper_pearson,
    holm_adjust, paired_bootstrap, tiered_minimum_effect,
};
pub use target_pack::{
    TARGET_PACK_SCHEMA_V2, TargetPackPolicyV2, TargetPackRuntimeV2, TargetPackV2,
};
