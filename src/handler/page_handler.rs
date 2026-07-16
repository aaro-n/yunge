//! 首页 — GET /
//!
//! 阶段 1 返回一个极简 HTML 欢迎页，确认 Web 服务已启动并可由浏览器访问。

use axum::{http::StatusCode, response::Html};

/// 返回首页 HTML
pub async fn index() -> (StatusCode, Html<&'static str>) {
    (StatusCode::OK, Html(INDEX_HTML))
}

/// 极简首页 — 后续替换为 SPA 入口
const INDEX_HTML: &str = r#"<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>云阁 Book Server</title>
<style>
*{margin:0;padding:0;box-sizing:border-box}
body{font-family:system-ui,-apple-system,"Segoe UI",Roboto,sans-serif;
background:linear-gradient(135deg,#0f172a 0%,#1e293b 50%,#334155 100%);
color:#e2e8f0;min-height:100vh;display:flex;align-items:center;justify-content:center}
.card{text-align:center;padding:3rem 2.5rem;border-radius:1rem;
background:rgba(30,41,59,0.85);backdrop-filter:blur(12px);
border:1px solid rgba(148,163,184,0.15);box-shadow:0 20px 60px rgba(0,0,0,0.4)}
h1{font-size:2.5rem;font-weight:700;margin-bottom:0.5rem;letter-spacing:-0.02em}
.badge{display:inline-block;padding:0.2rem 0.9rem;border-radius:999px;
font-size:0.85rem;font-weight:500;background:rgba(34,197,94,0.18);color:#4ade80;
border:1px solid rgba(34,197,94,0.25);margin-bottom:1.5rem}
p{color:#94a3b8;max-width:24rem;line-height:1.7;margin:0 auto}
footer{margin-top:2rem;font-size:0.8rem;color:#475569}
a{color:#38bdf8;text-decoration:none}
a:hover{text-decoration:underline}
</style>
</head>
<body>
<div class="card">
<h1>云阁 Book Server</h1>
<div class="badge">服务运行中</div>
<p>后端 API 服务已成功启动。<br>访问 <a href="/health">/health</a> 查看健康状态。</p>
<footer>Axum &middot; Rust &middot; Tokio</footer>
</div>
</body>
</html>"#;
