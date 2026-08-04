# Task 3: Environment configuration and redaction

Add non-serializable secret-bearing `ModelConfig` plus `sanitize_provider_error`. Read credentials/model/optional connection settings only from process environment. Debug output must redact credential and endpoint. Sanitization returns only static categories and never input text. Write privacy tests first with runtime-constructed synthetic values, then implement, run privacy/publication/docs checks, Clippy, and commit `security: isolate model connection configuration`.
