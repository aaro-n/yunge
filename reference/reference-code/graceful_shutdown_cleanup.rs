//! 参考模式：优雅关闭 + 后台任务清理顺序
//!
//! - **来源**: https://github.com/stumpapp/stump
//!   - `apps/server/src/utils/signal.rs`（ctrl_c / SIGTERM + cleanup，L1-36）
//!   - `apps/server/src/http_server.rs`（`with_graceful_shutdown` + cleanup 闭包，L120-180）
//! - **对应蓝图**: `79-基座与门禁规范.md` §2.1a（启动/关闭顺序）、`55` D-23/D-49
//! - **适配说明**: Stump 用 apalis Monitor 管理后台 worker；云阁 P0 不引入持久化任务
//!   队列（`55` D-19 / 79 不建 `base/task.rs`）。这里只保留关闭信号与顺序：
//!   停止接收新请求 → 等待在途请求 → 停止后台任务（P1 有时）→ 关闭连接池/资源。
//!   不要在 `Drop` 里做异步清理，也不要用 `std::process::exit` 跳过清理。

use std::future::Future;

use tokio::signal;
use tower_http::trace::TraceLayer;

/// 等待 Ctrl-C 或 Unix SIGTERM。
pub async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("failed to install SIGTERM handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {}
        _ = terminate => {}
    }

    tracing::info!("shutdown signal received");
}

/// 示例：带清理步骤的关闭 future。
///
/// P1 若新增后台任务，在 `cleanup` 中先通知任务停止并 await 其句柄，再返回；
/// 返回后 `axum::serve` 结束，连接池在进程退出时释放。
pub async fn run_with_cleanup(
    listener: tokio::net::TcpListener,
    app: axum::Router,
    cleanup: impl Future<Output = ()> + Send + 'static,
) -> anyhow::Result<()> {
    let app = app.layer(TraceLayer::new_for_http());

    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            shutdown_signal().await;
            tracing::info!("running cleanup");
            cleanup.await;
            tracing::info!("cleanup finished");
        })
        .await?;

    Ok(())
}

// P1 后台任务清理示例（P0 不实现）：
//
// let handle = tokio::spawn(worker(stop_rx));
// let cleanup = async move {
//     let _ = stop_tx.send(()).await;
//     let _ = handle.await; // 等待任务真正退出，再释放资源
// };
// run_with_cleanup(listener, app, cleanup).await?;
