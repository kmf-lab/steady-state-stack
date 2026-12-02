//! Part of `core/src/core_tx_stream_egress.rs`: the async send core loop for `StreamTx<StreamEgress>`.
//!
//! Why: ADR 000 keeps each source file small. The trait impl keeps one-line delegates; the bodies live here.
//! Invariant: each `*_impl` method has the same signature and behavior as the trait method that calls it.

#[allow(unused_imports)]
use super::*;

impl StreamTx<StreamEgress> {
    pub(super) async fn shared_send_async_core_impl(
        &mut self,
        payload: <Self as TxCore>::MsgIn<'_>,
        ident: ActorIdentity,
        saturation: SendSaturation,
        timeout: Option<Duration>,
    ) -> SendOutcome<<Self as TxCore>::MsgOut> {
        debug_assert!(
            self.control_channel.make_closed.is_some(),
            "Send called after channel marked closed"
        );
        debug_assert!(
            self.payload_channel.make_closed.is_some(),
            "Send called after channel marked closed"
        );
        let push_result = {
            let payload_tx = &mut self.payload_channel.tx;
            let item_tx = &mut self.control_channel.tx;
            if payload_tx.vacant_len() >= payload.len() && item_tx.vacant_len() >= 1 {
                let payload_size = payload_tx.push_slice(payload);
                debug_assert_eq!(payload_size, payload.len());
                let _ = item_tx.try_push(StreamEgress {
                    length: payload.len() as i32,
                });
                Ok(())
            } else {
                Err(StreamEgress {
                    length: payload.len() as i32,
                })
            }
        };
        match push_result {
            Ok(_) => SendOutcome::Success,
            Err(item) => {
                match saturation {
                    SendSaturation::AwaitForRoom => {}
                    #[allow(deprecated)]
                    SendSaturation::ReturnBlockedMsg => return SendOutcome::Blocked(item),
                    SendSaturation::WarnThenAwait => {
                        self.control_channel.report_tx_full_warning(ident);
                        self.payload_channel.report_tx_full_warning(ident);
                    }
                    SendSaturation::DebugWarnThenAwait => {
                        #[cfg(debug_assertions)]
                        {
                            self.control_channel.report_tx_full_warning(ident);
                            self.payload_channel.report_tx_full_warning(ident);
                        }
                    }
                }
                let has_room = async {
                    let _ = self.payload_channel.tx.wait_vacant(payload.len()).await;
                    let _ = self.control_channel.tx.wait_vacant(1).await;
                }
                .fuse();
                pin_mut!(has_room);
                let mut one_down = &mut self.control_channel.oneshot_shutdown;
                let timeout_future = match timeout {
                    Some(duration) => Either::Left(futures_timer::Delay::new(duration).fuse()),
                    None => Either::Right(pending::<()>().fuse()),
                };
                pin_mut!(timeout_future);
                if !one_down.is_terminated() {
                    select! {
                        _ = one_down => SendOutcome::Closed(item),
                        _ = has_room => {
                            let pushed = self.payload_channel.tx.push_slice(payload) == payload.len();
                            if !pushed {
                                error!("channel is closed");
                                return SendOutcome::Closed(item);
                            }
                            match self.control_channel.tx.push(item).await {
                                Ok(_) => SendOutcome::Success,
                                Err(t) => {
                                    error!("channel is closed");
                                    SendOutcome::Closed(t)
                                }
                            }
                        }
                        _ = timeout_future => SendOutcome::Timeout(item),
                    }
                } else {
                    SendOutcome::Closed(item)
                }
            }
        }
    }
}
