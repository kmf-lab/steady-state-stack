//! Part of `core/src/telemetry/metrics_server.rs`: the HTTP request handler of the built-in telemetry server (routes, headers, 404).
//!
//! Why: ADR 000 keeps each source file small. This file holds one cohesive group of items.
//! Invariant: names, signatures and behavior are the same as before the split; the parent re-imports them.

#[allow(unused_imports)]
use super::*;

// ss[impl telemetry.builtin-server+2]
pub(super) async fn handle_request<T>(
    mut stream: T,
    state: Arc<RwLock<MetricState>>,
) -> io::Result<()>
where
    T: AsyncRead + AsyncWrite + Unpin,
{
    let mut buffer = vec![0; 1024];
    let _ = stream.read(&mut buffer).await?;
    let request = String::from_utf8_lossy(&buffer);

    // Parse the HTTP request to get the method and path
    let mut parts = request.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("/");

    // Define the CORS header to include in all responses
    let cors_header = "Access-Control-Allow-Origin: *\r\n";

    // Handle OPTIONS requests for CORS preflight
    if method == "OPTIONS" {
        stream.write_all(b"HTTP/1.1 200 OK\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nContent-Length: 0\r\n\r\n").await?;
        return Ok(());
    }

    #[cfg(feature = "prometheus_metrics")]
    if path.starts_with("/me") {
        // for prometheus /metrics
        let metric = state.read().metric.clone(); // Arc clone is instant
        stream
            .write_all(
                format!(
                    "HTTP/1.1 200 OK\r\n{}Content-Type: text/plain\r\nContent-Length: ",
                    cors_header
                )
                .as_bytes(),
            )
            .await?;
        stream
            .write_all(itoa::Buffer::new().format(metric.len()).as_bytes())
            .await?;
        stream.write_all(b"\r\n\r\n").await?;
        stream.write_all(&metric).await?;
        return Ok(());
    }

    #[cfg(any(feature = "telemetry_server_builtin", feature = "telemetry_server_cdn"))]
    {
        if path.starts_with("/gr") {
            // for local telemetry /graph.dot

            let (data, can_write) = {
                let locked_state = state.read(); // Use READ lock
                let now_secs = locked_state.start_time.elapsed().as_secs();
                let last_secs = locked_state.last_disk_write.load(Ordering::Relaxed);

                let can_write =
                    now_secs >= last_secs.saturating_add(GRAPH_DOT_DISK_WRITE_INTERVAL_SECS);
                if can_write {
                    locked_state
                        .last_disk_write
                        .store(now_secs, Ordering::Relaxed);
                }
                (locked_state.doc.clone(), can_write)
            };

            stream
                .write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\n{}Content-Type: text/vnd.graphviz\r\nContent-Length: ",
                        cors_header
                    )
                    .as_bytes(),
                )
                .await?;
            stream
                .write_all(itoa::Buffer::new().format(data.len()).as_bytes())
                .await?;
            stream.write_all(b"\r\n\r\n").await?;
            stream.write_all(&data).await?;
            stream.flush().await?;

            if can_write {
                let _ = write_graph_dot_to_logs(&data).await;
            }

            return Ok(());
        } else if path.starts_with("/co") {
            // for /config
            let config = state.read().config.clone(); // Arc clone is instant
            stream
                .write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\n{}Content-Type: application/json\r\nContent-Length: ",
                        cors_header
                    )
                    .as_bytes(),
                )
                .await?;
            stream
                .write_all(itoa::Buffer::new().format(config.len()).as_bytes())
                .await?;
            stream.write_all(b"\r\n\r\n").await?;
            stream.write_all(&config).await?;
            return Ok(());
        } else if path.starts_with("/set?") {
            // example /set?rankdir=LR&show=label1,label2&hide=label3,label4
            let mut parts = path.split("?");
            if let Some(_part) = parts.next() {
                if let Some(part) = parts.next() {
                    let parts = part.split("&");
                    for part in parts {
                        let mut _parts = part.split("=");
                        // if let Some(key) = parts.next() {
                        //     if let Some(value) = parts.next() {
                        //         if "rankdir" == key {
                        //             rankdir = value;
                        //         }
                        //     }
                        // }
                    }
                }
            }
            // if rankdir.eq("LR") || rankdir.eq("TB") {
            //     _config.rankdir = rankdir.to_string();
            //     // TODO: Labels feature (commented out in original code)
            //     // if c.apply_labels(show, hide) {
            //     //     stream.write_all(format!("HTTP/1.1 200 OK\r\n{}Content-Length: 0\r\n\r\n", cors_header).as_bytes()).await?;
            //     //     return Ok(());
            //     // }
            // }
            stream
                .write_all(
                    format!(
                        "HTTP/1.1 400 Bad Request\r\n{}Content-Length: 0\r\n\r\n",
                        cors_header
                    )
                    .as_bytes(),
                )
                .await?;
            return Ok(());
        } else if path.eq("/") || path.starts_with("/in") || path.starts_with("/de") {
            // index
            stream.write_all(format!("HTTP/1.1 200 OK\r\n{}content-encoding: gzip\r\nContent-Type: text/html\r\nContent-Length: ", cors_header).as_bytes()).await?;
            stream
                .write_all(
                    itoa::Buffer::new()
                        .format(CONTENT_INDEX_HTML_GZ.len())
                        .as_bytes(),
                )
                .await?;
            stream.write_all(b"\r\n\r\n").await?;
            stream.write_all(CONTENT_INDEX_HTML_GZ).await?;
            return Ok(());
        } else if path.starts_with("/im") && path.len().ge(&15) {
            // /images/*
            if path.as_bytes()[8].eq(&b'z') {
                if path.as_bytes()[13].eq(&b'i') {
                    if path.len().ge(&30) {
                        // "/images/zoom-in-icon-disabled.svg"
                        let data = CONTENT_ZOOM_IN_ICON_DISABLED_SVG.as_bytes();
                        stream.write_all(format!("HTTP/1.1 200 OK\r\n{}Content-Type: image/svg+xml\r\nContent-Length: ", cors_header).as_bytes()).await?;
                        stream
                            .write_all(itoa::Buffer::new().format(data.len()).as_bytes())
                            .await?;
                        stream.write_all(b"\r\n\r\n").await?;
                        stream.write_all(data).await?;
                    } else {
                        // "/images/zoom-in-icon.svg"
                        let data = CONTENT_ZOOM_IN_ICON_SVG.as_bytes();
                        stream.write_all(format!("HTTP/1.1 200 OK\r\n{}Content-Type: image/svg+xml\r\nContent-Length: ", cors_header).as_bytes()).await?;
                        stream
                            .write_all(itoa::Buffer::new().format(data.len()).as_bytes())
                            .await?;
                        stream.write_all(b"\r\n\r\n").await?;
                        stream.write_all(data).await?;
                    }
                } else if path.len().ge(&30) {
                    // "/images/zoom-out-icon-disabled.svg"
                    let data = CONTENT_ZOOM_OUT_ICON_DISABLED_SVG.as_bytes();
                    stream.write_all(format!("HTTP/1.1 200 OK\r\n{}Content-Type: image/svg+xml\r\nContent-Length: ", cors_header).as_bytes()).await?;
                    stream
                        .write_all(itoa::Buffer::new().format(data.len()).as_bytes())
                        .await?;
                    stream.write_all(b"\r\n\r\n").await?;
                    stream.write_all(data).await?;
                } else {
                    // "/images/zoom-out-icon.svg"
                    let data = CONTENT_ZOOM_OUT_ICON_SVG.as_bytes();
                    stream.write_all(format!("HTTP/1.1 200 OK\r\n{}Content-Type: image/svg+xml\r\nContent-Length: ", cors_header).as_bytes()).await?;
                    stream
                        .write_all(itoa::Buffer::new().format(data.len()).as_bytes())
                        .await?;
                    stream.write_all(b"\r\n\r\n").await?;
                    stream.write_all(data).await?;
                }
            } else if path.as_bytes()[11].eq(&b'r') {
                if path.len().ge(&22) {
                    // "/images/refresh-time-icon.svg"
                    let data = CONTENT_REFRESH_TIME_ICON_SVG.as_bytes();
                    stream.write_all(format!("HTTP/1.1 200 OK\r\n{}Content-Type: image/svg+xml\r\nContent-Length: ", cors_header).as_bytes()).await?;
                    stream
                        .write_all(itoa::Buffer::new().format(data.len()).as_bytes())
                        .await?;
                    stream.write_all(b"\r\n\r\n").await?;
                    stream.write_all(data).await?;
                } else {
                    // "/images/user-icon.svg"
                    let data = CONTENT_USER_ICON_SVG.as_bytes();
                    stream.write_all(format!("HTTP/1.1 200 OK\r\n{}Content-Type: image/svg+xml\r\nContent-Length: ", cors_header).as_bytes()).await?;
                    stream
                        .write_all(itoa::Buffer::new().format(data.len()).as_bytes())
                        .await?;
                    stream.write_all(b"\r\n\r\n").await?;
                    stream.write_all(data).await?;
                }
            } else if path.as_bytes()[8].eq(&b'd') {
                // "/images/download.png"
                stream
                    .write_all(
                        format!(
                            "HTTP/1.1 200 OK\r\n{}Content-Type: image/png\r\nContent-Length: ",
                            cors_header
                        )
                        .as_bytes(),
                    )
                    .await?;
                stream
                    .write_all(
                        itoa::Buffer::new()
                            .format(CONTENT_DOWNLOAD_ICON_PNG.len())
                            .as_bytes(),
                    )
                    .await?;
                stream.write_all(b"\r\n\r\n").await?;
                stream.write_all(CONTENT_DOWNLOAD_ICON_PNG).await?;
            } else if path.len().ge(&22) {
                // "/images/preview-icon.svg"
                stream
                    .write_all(
                        format!(
                            "HTTP/1.1 200 OK\r\n{}Content-Type: image/svg+xml\r\nContent-Length: ",
                            cors_header
                        )
                        .as_bytes(),
                    )
                    .await?;
                stream
                    .write_all(
                        itoa::Buffer::new()
                            .format(CONTENT_PREVIEW_ICON_GZ.len())
                            .as_bytes(),
                    )
                    .await?;
                stream.write_all(b"\r\n\r\n").await?;
                stream.write_all(CONTENT_PREVIEW_ICON_GZ).await?;
            } else {
                // "/images/spinner.gif"
                stream
                    .write_all(
                        format!(
                            "HTTP/1.1 200 OK\r\n{}Content-Type: image/gif\r\nContent-Length: ",
                            cors_header
                        )
                        .as_bytes(),
                    )
                    .await?;
                stream
                    .write_all(
                        itoa::Buffer::new()
                            .format(CONTENT_SPINNER_GIF.len())
                            .as_bytes(),
                    )
                    .await?;
                stream.write_all(b"\r\n\r\n").await?;
                stream.write_all(CONTENT_SPINNER_GIF).await?;
            }
            return Ok(());
        } else if path.starts_with("/we") {
            // "/webworker.js"
            stream.write_all(format!("HTTP/1.1 200 OK\r\n{}content-encoding: gzip\r\nContent-Type: text/javascript\r\nContent-Length: ", cors_header).as_bytes()).await?;
            stream
                .write_all(
                    itoa::Buffer::new()
                        .format(CONTENT_WEBWORKER_JS_GZ.len())
                        .as_bytes(),
                )
                .await?;
            stream.write_all(b"\r\n\r\n").await?;
            stream.write_all(CONTENT_WEBWORKER_JS_GZ).await?;
            return Ok(());
        } else if path.starts_with("/do") {
            if path.ends_with(".css") {
                // "/dot-viewer.css"
                stream.write_all(format!("HTTP/1.1 200 OK\r\n{}content-encoding: gzip\r\nContent-Type: text/css\r\nContent-Length: ", cors_header).as_bytes()).await?;
                stream
                    .write_all(
                        itoa::Buffer::new()
                            .format(CONTENT_DOT_VIEWER_CSS_GZ.len())
                            .as_bytes(),
                    )
                    .await?;
                stream.write_all(b"\r\n\r\n").await?;
                stream.write_all(CONTENT_DOT_VIEWER_CSS_GZ).await?;
            } else {
                // "/dot-viewer.js"
                stream.write_all(format!("HTTP/1.1 200 OK\r\n{}content-encoding: gzip\r\nContent-Type: text/javascript\r\nContent-Length: ", cors_header).as_bytes()).await?;
                stream
                    .write_all(
                        itoa::Buffer::new()
                            .format(CONTENT_DOT_VIEWER_JS_GZ.len())
                            .as_bytes(),
                    )
                    .await?;
                stream.write_all(b"\r\n\r\n").await?;
                stream.write_all(CONTENT_DOT_VIEWER_JS_GZ).await?;
            }
            return Ok(());
        } else if path.starts_with("/vi") {
            // "/viz-lite.js"
            stream.write_all(format!("HTTP/1.1 200 OK\r\n{}content-encoding: gzip\r\nContent-Type: text/javascript\r\nContent-Length: ", cors_header).as_bytes()).await?;
            stream
                .write_all(
                    itoa::Buffer::new()
                        .format(CONTENT_VIZ_LITE_GZ.len())
                        .as_bytes(),
                )
                .await?;
            stream.write_all(b"\r\n\r\n").await?;
            stream.write_all(CONTENT_VIZ_LITE_GZ).await?;
            return Ok(());
        } else {
            stream
                .write_all(
                    format!(
                        "HTTP/1.1 404 Not Found\r\n{}Content-Length: 0\r\n\r\n",
                        cors_header
                    )
                    .as_bytes(),
                )
                .await?;
            return Ok(());
        }
    }

    #[allow(unreachable_code)]
    {
        stream
            .write_all(
                format!(
                    "HTTP/1.1 404 Not Found\r\n{}Content-Length: 0\r\n\r\n",
                    cors_header
                )
                .as_bytes(),
            )
            .await
    }
}
