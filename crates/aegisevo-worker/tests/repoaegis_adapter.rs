use aegisevo_worker::{HttpRepoAegisAdapter, RepoAegisAdapter};
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

async fn fake_repoaegis() -> (String, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let handle = tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            tokio::spawn(async move {
                let mut buf = vec![0u8; 4096];
                let Ok(_) = socket.read(&mut buf).await else {
                    return;
                };
                let request = String::from_utf8_lossy(&buf).to_string();
                let body = if request.starts_with("POST /v1/tasks ") {
                    json!({
                        "task_id": "task-abc",
                        "status": "pending",
                        "plan_hash": null,
                        "changed_files": [],
                        "pr_draft_title": null,
                    })
                    .to_string()
                } else if request.contains("/v1/tasks/task-abc") && request.starts_with("GET ") {
                    json!({
                        "task_id": "task-abc",
                        "status": "completed",
                        "plan_hash": "a".repeat(64),
                        "changed_files": ["docs/usage.md"],
                        "pr_draft_title": "docs: add usage guide",
                    })
                    .to_string()
                } else {
                    json!({"detail": "not found"}).to_string()
                };
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = socket.write_all(response.as_bytes()).await;
            });
        }
    });
    (format!("http://{addr}"), handle)
}

#[tokio::test]
async fn adapter_creates_and_reads_task_from_repoaegis_api() {
    let (base_url, server) = fake_repoaegis().await;
    let adapter = HttpRepoAegisAdapter::new(base_url);

    let created = adapter
        .create_task(
            &aegisevo_worker::CreateTaskRequest {
                repo_id: "ETOLucy/RepoAegis".to_string(),
                commit_sha: "a".repeat(40),
                base_branch: "main".to_string(),
                issue: aegisevo_worker::IssueRequest {
                    title: "Add usage guide".to_string(),
                    body: "Create docs/usage.md".to_string(),
                    number: 1,
                },
            },
            "demo-secret",
        )
        .await
        .expect("create");

    assert_eq!(created.task_id, "task-abc");
    assert_eq!(created.status, "pending");

    let read = adapter
        .get_task("task-abc", "demo-secret")
        .await
        .expect("get");

    assert_eq!(read.status, "completed");
    assert_eq!(read.changed_files, vec!["docs/usage.md"]);
    assert_eq!(
        read.pr_draft_title.as_deref(),
        Some("docs: add usage guide")
    );

    server.abort();
}
