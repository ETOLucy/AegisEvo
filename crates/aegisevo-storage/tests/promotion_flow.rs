#![cfg(feature = "postgres-integration")]

use std::collections::BTreeSet;

use aegisevo_control::{
    CreateApproval, CreatePromotion, Principal, PrincipalId, PromotionId, PromotionStatus, Role,
    TenantId, TokenFingerprint, TransitionPromotion,
};
use aegisevo_storage::PgStore;
use sqlx::PgPool;

fn manager() -> Principal {
    Principal {
        principal_id: PrincipalId::parse("prn_00000000000000000000000000000001").unwrap(),
        tenant_id: TenantId::parse("ten_00000000000000000000000000000001").unwrap(),
        roles: BTreeSet::from([Role::Approver, Role::ReleaseManager]),
        token_fingerprint: TokenFingerprint::parse("a".repeat(64)).unwrap(),
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn promotion_requires_gate_approval_versions_and_keeps_history(pool: PgPool) {
    let store = PgStore::from_pool(pool);
    store.bootstrap_tenant(&manager(), "fixture").await.unwrap();
    store
        .insert_promotion_fixture(&manager().tenant_id)
        .await
        .unwrap();
    let promotion_id = PromotionId::parse("prom_00000000000000000000000000000001").unwrap();
    let mut view = store
        .create_promotion(
            &manager(),
            &promotion_id,
            &CreatePromotion {
                candidate_id: format!("cand_{}", "b".repeat(64)),
                target_digest: "0".repeat(64),
                evaluator_digest: "1".repeat(64),
                channel: "production".into(),
                gate_decision_id: format!("gate_{}", "c".repeat(64)),
            },
        )
        .await
        .unwrap();
    assert_eq!(view.status, PromotionStatus::Evaluated);
    view = store
        .transition_promotion(
            &manager(),
            &promotion_id,
            &TransitionPromotion::new(0, PromotionStatus::Challenger, None),
        )
        .await
        .unwrap();
    assert_eq!(view.version, 1);
    assert!(
        store
            .transition_promotion(
                &manager(),
                &promotion_id,
                &TransitionPromotion::new(1, PromotionStatus::Canary, None)
            )
            .await
            .is_err()
    );
    let approval = store
        .create_approval(
            &manager(),
            &promotion_id,
            &CreateApproval {
                reason: "reviewed fixture evidence".into(),
            },
        )
        .await
        .unwrap();
    view = store
        .transition_promotion(
            &manager(),
            &promotion_id,
            &TransitionPromotion::new(1, PromotionStatus::Canary, Some(approval)),
        )
        .await
        .unwrap();
    assert_eq!(view.status, PromotionStatus::Canary);
    assert!(
        store
            .transition_promotion(
                &manager(),
                &promotion_id,
                &TransitionPromotion::new(1, PromotionStatus::Active, None)
            )
            .await
            .is_err()
    );
    assert_eq!(
        store
            .promotion_history(&manager().tenant_id, &promotion_id)
            .await
            .unwrap()
            .len(),
        2
    );
}
