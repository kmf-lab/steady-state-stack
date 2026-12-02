//! Part of `core/src/telemetry/metrics_server.rs`: telemetry web assets embedded at compile time (one empty and one real const per asset, chosen by feature).
//!
//! Why: ADR 000 keeps each source file small. This file holds one cohesive group of items.
//! Invariant: names, signatures and behavior are the same as before the split; the parent re-imports them.

#[allow(unused_imports)]
use super::*;

// --- Telemetry assets embedded at compile time (gzip or raw bytes) ---------------------------
//
// **Never** embed build-generated telemetry blobs using paths under `../../target/...` or only
// `CARGO_TARGET_DIR`. Those paths are not guaranteed to match where `build.rs` wrote the files
// (workspace `target/` vs `core/target/`), which once produced binaries that served empty
// `viz-lite.js` and broke `importScripts` in the web worker.
//
// `build.rs` writes the following **flat basenames** into Cargo’s `OUT_DIR`; `env!("OUT_DIR")`
// here resolves to that same directory when `rustc` compiles this crate. Keep names in sync with
// `build.rs` (`viz-lite.js.gz`, `index.html.gz`, `webworker.js.gz`, `dot-viewer.js.gz`,
// `dot-viewer.css.gz`, `spinner.gif`).
//
// Repo-tracked SVGs under `../../static/telemetry/...` stay on those paths — they are not
// `build.rs` outputs and are not placed in `OUT_DIR`.
#[allow(dead_code)]
#[cfg(any(
    docsrs,
    feature = "telemetry_server_cdn",
    not(feature = "telemetry_server_builtin")
))]
// ss[impl telemetry.builtin-server+2]
pub(super) const CONTENT_VIZ_LITE_GZ: &[u8] = &[];
#[allow(dead_code)]
#[cfg(all(
    not(any(docsrs, feature = "telemetry_server_cdn")),
    feature = "telemetry_server_builtin"
))]
// ss[impl telemetry.builtin-server+2]
pub(super) const CONTENT_VIZ_LITE_GZ: &[u8] = if steady_config::TELEMETRY_SERVER {
    include_bytes!(concat!(env!("OUT_DIR"), "/viz-lite.js.gz"))
} else {
    &[]
};

#[allow(dead_code)]
#[cfg(any(
    docsrs,
    not(any(feature = "telemetry_server_cdn", feature = "telemetry_server_builtin"))
))]
// ss[impl telemetry.builtin-server+2]
pub(super) const CONTENT_INDEX_HTML_B64: &[u8] = &[];
#[allow(dead_code)]
#[cfg(all(
    not(docsrs),
    any(feature = "telemetry_server_cdn", feature = "telemetry_server_builtin")
))]
// ss[impl telemetry.builtin-server+2]
pub(super) const CONTENT_INDEX_HTML_GZ: &[u8] = if steady_config::TELEMETRY_SERVER {
    include_bytes!(concat!(env!("OUT_DIR"), "/index.html.gz"))
} else {
    &[]
};

#[allow(dead_code)]
#[cfg(any(
    docsrs,
    not(any(feature = "telemetry_server_cdn", feature = "telemetry_server_builtin"))
))]
// ss[impl telemetry.builtin-server+2]
pub(super) const CONTENT_DOT_VIEWER_JS_B64: &[u8] = &[];
#[allow(dead_code)]
#[cfg(all(
    not(docsrs),
    any(feature = "telemetry_server_cdn", feature = "telemetry_server_builtin")
))]
// ss[impl telemetry.builtin-server+2]
// ss[impl telemetry.live-title+2]
pub(super) const CONTENT_DOT_VIEWER_JS_GZ: &[u8] = if steady_config::TELEMETRY_SERVER {
    include_bytes!(concat!(env!("OUT_DIR"), "/dot-viewer.js.gz"))
} else {
    &[]
};

#[allow(dead_code)]
#[cfg(any(
    docsrs,
    not(any(feature = "telemetry_server_cdn", feature = "telemetry_server_builtin"))
))]
// ss[impl telemetry.builtin-server+2]
pub(super) const CONTENT_DOT_VIEWER_CSS_B64: &[u8] = &[];
#[allow(dead_code)]
#[cfg(all(
    not(docsrs),
    any(feature = "telemetry_server_cdn", feature = "telemetry_server_builtin")
))]
// ss[impl telemetry.builtin-server+2]
pub(super) const CONTENT_DOT_VIEWER_CSS_GZ: &[u8] = if steady_config::TELEMETRY_SERVER {
    include_bytes!(concat!(env!("OUT_DIR"), "/dot-viewer.css.gz"))
} else {
    &[]
};

#[allow(dead_code)]
#[cfg(any(
    docsrs,
    not(any(feature = "telemetry_server_cdn", feature = "telemetry_server_builtin"))
))]
// ss[impl telemetry.builtin-server+2]
pub(super) const CONTENT_WEBWORKER_JS_B64: &[u8] = &[];
#[allow(dead_code)]
#[cfg(all(
    not(docsrs),
    any(feature = "telemetry_server_cdn", feature = "telemetry_server_builtin")
))]
// ss[impl telemetry.builtin-server+2]
// ss[impl telemetry.live-title+2]
pub(super) const CONTENT_WEBWORKER_JS_GZ: &[u8] = if steady_config::TELEMETRY_SERVER {
    include_bytes!(concat!(env!("OUT_DIR"), "/webworker.js.gz"))
} else {
    &[]
};

#[allow(dead_code)]
#[cfg(any(
    docsrs,
    not(any(feature = "telemetry_server_cdn", feature = "telemetry_server_builtin"))
))]
// ss[impl telemetry.builtin-server+2]
pub(super) const CONTENT_SPINNER_GIF_B64: &[u8] = &[];
#[allow(dead_code)]
#[cfg(all(
    not(docsrs),
    any(feature = "telemetry_server_cdn", feature = "telemetry_server_builtin")
))]
// ss[impl telemetry.builtin-server+2]
pub(super) const CONTENT_SPINNER_GIF: &[u8] = if steady_config::TELEMETRY_SERVER {
    include_bytes!(concat!(env!("OUT_DIR"), "/spinner.gif"))
} else {
    &[]
};

#[allow(dead_code)]
#[cfg(any(
    docsrs,
    not(any(feature = "telemetry_server_cdn", feature = "telemetry_server_builtin"))
))]
// ss[impl telemetry.builtin-server+2]
pub(super) const CONTENT_PREVIEW_ICON_SVG: &[u8] = &[];
#[allow(dead_code)]
#[cfg(all(
    not(docsrs),
    any(feature = "telemetry_server_cdn", feature = "telemetry_server_builtin")
))]
// ss[impl telemetry.builtin-server+2]
pub(super) const CONTENT_PREVIEW_ICON_GZ: &[u8] = if steady_config::TELEMETRY_SERVER {
    include_bytes!("../../static/telemetry/images/preview-icon.svg")
} else {
    &[]
};

#[allow(dead_code)]
#[cfg(any(
    docsrs,
    not(any(feature = "telemetry_server_cdn", feature = "telemetry_server_builtin"))
))]
// ss[impl telemetry.builtin-server+2]
pub(super) const CONTENT_REFRESH_TIME_ICON_SVG: &str = "";
#[allow(dead_code)]
#[cfg(all(
    not(docsrs),
    any(feature = "telemetry_server_cdn", feature = "telemetry_server_builtin")
))]
// ss[impl telemetry.builtin-server+2]
pub(super) const CONTENT_REFRESH_TIME_ICON_SVG: &str = if steady_config::TELEMETRY_SERVER {
    include_str!("../../static/telemetry/images/refresh-time-icon.svg")
} else {
    ""
};

#[allow(dead_code)]
#[cfg(any(
    docsrs,
    not(any(feature = "telemetry_server_cdn", feature = "telemetry_server_builtin"))
))]
// ss[impl telemetry.builtin-server+2]
pub(super) const CONTENT_USER_ICON_SVG: &str = "";
#[allow(dead_code)]
#[cfg(all(
    not(docsrs),
    any(feature = "telemetry_server_cdn", feature = "telemetry_server_builtin")
))]
// ss[impl telemetry.builtin-server+2]
pub(super) const CONTENT_USER_ICON_SVG: &str = if steady_config::TELEMETRY_SERVER {
    include_str!("../../static/telemetry/images/user-icon.svg")
} else {
    ""
};

#[allow(dead_code)]
#[cfg(any(
    docsrs,
    not(any(feature = "telemetry_server_cdn", feature = "telemetry_server_builtin"))
))]
// ss[impl telemetry.builtin-server+2]
pub(super) const CONTENT_ZOOM_IN_ICON_SVG: &str = "";
#[allow(dead_code)]
#[cfg(all(
    not(docsrs),
    any(feature = "telemetry_server_cdn", feature = "telemetry_server_builtin")
))]
// ss[impl telemetry.builtin-server+2]
pub(super) const CONTENT_ZOOM_IN_ICON_SVG: &str = if steady_config::TELEMETRY_SERVER {
    include_str!("../../static/telemetry/images/zoom-in-icon.svg")
} else {
    ""
};

#[allow(dead_code)]
#[cfg(any(
    docsrs,
    not(any(feature = "telemetry_server_cdn", feature = "telemetry_server_builtin"))
))]
// ss[impl telemetry.builtin-server+2]
pub(super) const CONTENT_ZOOM_IN_ICON_DISABLED_SVG: &str = "";
#[allow(dead_code)]
#[cfg(all(
    not(docsrs),
    any(feature = "telemetry_server_cdn", feature = "telemetry_server_builtin")
))]
// ss[impl telemetry.builtin-server+2]
pub(super) const CONTENT_ZOOM_IN_ICON_DISABLED_SVG: &str = if steady_config::TELEMETRY_SERVER {
    include_str!("../../static/telemetry/images/zoom-in-icon-disabled.svg")
} else {
    ""
};

#[allow(dead_code)]
#[cfg(any(
    docsrs,
    not(any(feature = "telemetry_server_cdn", feature = "telemetry_server_builtin"))
))]
// ss[impl telemetry.builtin-server+2]
pub(super) const CONTENT_ZOOM_OUT_ICON_SVG: &str = "";
#[allow(dead_code)]
#[cfg(all(
    not(docsrs),
    any(feature = "telemetry_server_cdn", feature = "telemetry_server_builtin")
))]
// ss[impl telemetry.builtin-server+2]
pub(super) const CONTENT_ZOOM_OUT_ICON_SVG: &str = if steady_config::TELEMETRY_SERVER {
    include_str!("../../static/telemetry/images/zoom-out-icon.svg")
} else {
    ""
};

#[allow(dead_code)]
#[cfg(any(
    docsrs,
    not(any(feature = "telemetry_server_cdn", feature = "telemetry_server_builtin"))
))]
// ss[impl telemetry.builtin-server+2]
pub(super) const CONTENT_ZOOM_OUT_ICON_DISABLED_SVG: &str = "";
#[allow(dead_code)]
#[cfg(all(
    not(docsrs),
    any(feature = "telemetry_server_cdn", feature = "telemetry_server_builtin")
))]
// ss[impl telemetry.builtin-server+2]
pub(super) const CONTENT_ZOOM_OUT_ICON_DISABLED_SVG: &str = if steady_config::TELEMETRY_SERVER {
    include_str!("../../static/telemetry/images/zoom-out-icon-disabled.svg")
} else {
    ""
};

#[allow(dead_code)]
#[cfg(any(
    docsrs,
    not(any(feature = "telemetry_server_cdn", feature = "telemetry_server_builtin"))
))]
// ss[impl telemetry.builtin-server+2]
pub(super) const CONTENT_DOWNLOAD_ICON_PNG: &[u8] = &[];
#[allow(dead_code)]
#[cfg(all(
    not(docsrs),
    any(feature = "telemetry_server_cdn", feature = "telemetry_server_builtin")
))]
// ss[impl telemetry.builtin-server+2]
pub(super) const CONTENT_DOWNLOAD_ICON_PNG: &[u8] = if steady_config::TELEMETRY_SERVER {
    include_bytes!("../../static/telemetry/images/download.png")
} else {
    &[]
};
