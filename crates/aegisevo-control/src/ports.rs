use std::time::SystemTime;

use uuid::Uuid;

use crate::{CorrelationId, EventId, ExperimentId, JobId, PromotionId};

pub trait Clock: Send + Sync {
    fn now(&self) -> SystemTime;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> SystemTime {
        SystemTime::now()
    }
}

pub trait IdSource: Send + Sync {
    fn experiment_id(&self) -> ExperimentId;
    fn job_id(&self) -> JobId;
    fn promotion_id(&self) -> PromotionId;
    fn event_id(&self) -> EventId;
    fn correlation_id(&self) -> CorrelationId;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RandomIdSource;

fn random_suffix() -> String {
    Uuid::new_v4().simple().to_string()
}

impl IdSource for RandomIdSource {
    fn experiment_id(&self) -> ExperimentId {
        ExperimentId::parse(format!("exp_{}", random_suffix())).expect("UUID v4 is a valid ID")
    }

    fn job_id(&self) -> JobId {
        JobId::parse(format!("job_{}", random_suffix())).expect("UUID v4 is a valid ID")
    }

    fn promotion_id(&self) -> PromotionId {
        PromotionId::parse(format!("prom_{}", random_suffix())).expect("UUID v4 is a valid ID")
    }

    fn event_id(&self) -> EventId {
        EventId::parse(format!("evt_{}", random_suffix())).expect("UUID v4 is a valid ID")
    }

    fn correlation_id(&self) -> CorrelationId {
        CorrelationId::parse(format!("cor_{}", random_suffix())).expect("UUID v4 is a valid ID")
    }
}
