//! In-memory fuzz harness stream and entry point for the telemetry HTTP server.

#[allow(unused_imports)]
use super::*;

/// In-memory stream for the fuzz entry: reads the request, keeps the response.
#[cfg(any(feature = "fuzzing", test))]
struct FuzzStream {
    input: futures::io::Cursor<Vec<u8>>,
    output: Vec<u8>,
}

#[cfg(any(feature = "fuzzing", test))]
impl futures::io::AsyncRead for FuzzStream {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut std::task::Context<'_>, buf: &mut [u8]) -> std::task::Poll<io::Result<usize>> {
        futures::io::AsyncRead::poll_read(Pin::new(&mut self.input), cx, buf)
    }
}

#[cfg(any(feature = "fuzzing", test))]
impl futures::io::AsyncWrite for FuzzStream {
    fn poll_write(mut self: Pin<&mut Self>, _cx: &mut std::task::Context<'_>, buf: &[u8]) -> std::task::Poll<io::Result<usize>> {
        self.output.extend_from_slice(buf);
        std::task::Poll::Ready(Ok(buf.len()))
    }
    fn poll_flush(self: Pin<&mut Self>, _cx: &mut std::task::Context<'_>) -> std::task::Poll<io::Result<()>> {
        std::task::Poll::Ready(Ok(()))
    }
    fn poll_close(self: Pin<&mut Self>, _cx: &mut std::task::Context<'_>) -> std::task::Poll<io::Result<()>> {
        std::task::Poll::Ready(Ok(()))
    }
}

/// Serves one raw request through the telemetry HTTP handler and returns the response bytes.
///
/// The disk write of `logs/graph.dot` is disabled, so a fuzz run does not write files.
// ss[impl verify.process.fuzz+4]
// ss[impl telemetry.builtin-server+2]
#[cfg(any(feature = "fuzzing", test))]
pub(crate) fn fuzz_serve_request(request: &[u8]) -> Vec<u8> {
    let state = Arc::new(RwLock::new(MetricState {
        doc: Bytes::from_static(b"digraph G {}"),
        metric: Bytes::from_static(b"# metrics\n"),
        config: Bytes::from_static(b"{}"),
        last_disk_write: Arc::new(AtomicU64::new(u64::MAX)),
        start_time: Instant::now(),
    }));
    let mut stream = FuzzStream { input: futures::io::Cursor::new(request.to_vec()), output: Vec::new() };
    futures::executor::block_on(handle_request(&mut stream, state)).expect("in-memory stream does not fail");
    stream.output
}

