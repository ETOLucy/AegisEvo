pub fn sanitize_provider_error(error: &str) -> &'static str {
    let normalized = error.to_ascii_lowercase();
    if normalized.contains("429") || normalized.contains("rate limit") {
        "provider_rate_limited"
    } else if normalized.contains("json")
        || normalized.contains("decode")
        || normalized.contains("invalid response")
    {
        "provider_invalid_response"
    } else {
        "provider_transport_error"
    }
}
