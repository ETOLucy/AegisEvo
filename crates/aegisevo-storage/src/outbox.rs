use aegisevo_control::{ControlError, EventId, TenantId};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Row;

use crate::PgStore;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct OutboxEventView {
    pub tenant_id: TenantId,
    pub event_id: EventId,
    pub topic: String,
    pub aggregate_id: String,
    pub payload: Value,
    pub fencing_token: u64,
}

impl PgStore {
    pub async fn claim_outbox(
        &self,
        consumer_id: &str,
        limit: i64,
    ) -> Result<Vec<OutboxEventView>, ControlError> {
        if consumer_id.is_empty() || consumer_id.len() > 128 || !(1..=1000).contains(&limit) {
            return Err(ControlError::InvalidArgument("invalid outbox claim"));
        }
        let mut tx = self
            .pool()
            .begin()
            .await
            .map_err(|_| ControlError::Internal)?;
        let rows=sqlx::query("SELECT e.tenant_id,e.event_id,e.topic,e.aggregate_id,e.payload FROM outbox_events e WHERE NOT EXISTS (SELECT 1 FROM outbox_deliveries d WHERE d.tenant_id=e.tenant_id AND d.event_id=e.event_id AND d.consumer_id=$1 AND d.status='delivered') ORDER BY e.created_at,e.event_id FOR UPDATE SKIP LOCKED LIMIT $2")
            .bind(consumer_id).bind(limit).fetch_all(&mut *tx).await.map_err(|_|ControlError::Internal)?;
        let mut events = Vec::with_capacity(rows.len());
        for row in rows {
            let tenant: String = row.get("tenant_id");
            let event: String = row.get("event_id");
            let token:i64=sqlx::query_scalar("INSERT INTO outbox_deliveries (tenant_id,event_id,consumer_id,status,fencing_token,lease_expires_at) VALUES ($1,$2,$3,'claimed',1,transaction_timestamp()+interval '30 seconds') ON CONFLICT (tenant_id,event_id,consumer_id) DO UPDATE SET status='claimed',fencing_token=outbox_deliveries.fencing_token+1,lease_expires_at=transaction_timestamp()+interval '30 seconds' RETURNING fencing_token")
                .bind(&tenant).bind(&event).bind(consumer_id).fetch_one(&mut *tx).await.map_err(|_|ControlError::Internal)?;
            events.push(OutboxEventView {
                tenant_id: TenantId::parse(tenant)?,
                event_id: EventId::parse(event)?,
                topic: row.get("topic"),
                aggregate_id: row.get("aggregate_id"),
                payload: row.get("payload"),
                fencing_token: u64::try_from(token).map_err(|_| ControlError::Internal)?,
            });
        }
        tx.commit().await.map_err(|_| ControlError::Internal)?;
        Ok(events)
    }

    pub async fn ack_outbox(
        &self,
        consumer_id: &str,
        event: &OutboxEventView,
    ) -> Result<(), ControlError> {
        let result=sqlx::query("UPDATE outbox_deliveries SET status='delivered',delivered_at=transaction_timestamp(),lease_expires_at=NULL WHERE tenant_id=$1 AND event_id=$2 AND consumer_id=$3 AND status='claimed' AND fencing_token=$4")
            .bind(event.tenant_id.as_str()).bind(event.event_id.as_str()).bind(consumer_id).bind(i64::try_from(event.fencing_token).map_err(|_|ControlError::LeaseLost)?).execute(self.pool()).await.map_err(|_|ControlError::Internal)?;
        if result.rows_affected() != 1 {
            return Err(ControlError::LeaseLost);
        }
        Ok(())
    }
}
