#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TelemetryError {
    ForbiddenAttribute,
    InvalidValue,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TelemetryAttribute {
    name: &'static str,
    value: String,
}

impl TelemetryAttribute {
    pub fn new(name: &'static str, value: impl Into<String>) -> Result<Self, TelemetryError> {
        const ALLOWED: &[&str] = &[
            "tenant_id",
            "principal_id",
            "experiment_id",
            "candidate_id",
            "job_id",
            "promotion_id",
            "route_id",
            "command_outcome",
            "job_status",
            "pathology_where",
            "pathology_why",
        ];
        if !ALLOWED.contains(&name) {
            return Err(TelemetryError::ForbiddenAttribute);
        }
        let value = value.into();
        if value.is_empty()
            || value.len() > 128
            || !value.bytes().all(|b| (0x20..=0x7e).contains(&b))
        {
            return Err(TelemetryError::InvalidValue);
        }
        Ok(Self { name, value })
    }

    pub fn name(&self) -> &str {
        self.name
    }
    pub fn value(&self) -> &str {
        &self.value
    }
}
