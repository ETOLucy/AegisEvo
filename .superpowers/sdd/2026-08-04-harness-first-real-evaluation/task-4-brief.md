# Task 4: OpenAI-compatible Responses gateway

Use current official Responses API request/response shapes. Add a rustls-only Reqwest client, bounded request/response bodies, task budget preflight, static errors, usage extraction, latency, and estimated cost. Keep credential and endpoint inside the adapter boundary and never expose transport text. Tests use loopback Axum only and cover success usage fields, 429, malformed JSON, transport failure, and budget rejection. Commit `feat: add bounded model gateway`.
