use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use termate_core::{Coord, GameMode, PieceKind, Side};
use iroh::endpoint::{RecvStream, SendStream};
use iroh::{Endpoint, NodeAddr, RelayMode};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::{broadcast, mpsc, Mutex};

pub const ALPN: &[u8] = b"termate/chess/1";

/// Wire protocol messages framed with a 4-byte big-endian length prefix.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum NetMsg {
    JoinRequest {
        as_spectator: bool,
    },
    Welcome {
        mode: GameMode,
        assigned_side: Option<Side>,
        history_uci: Vec<String>,
    },
    Move {
        from: Coord,
        to: Coord,
        promotion: Option<PieceKind>,
        uci: String,
    },
    Resign {
        loser: Side,
    },
    Chat {
        sender: String,
        text: String,
    },
}

/// Events emitted from `termate-net` to the TUI.
#[derive(Debug, Clone)]
pub enum P2pEvent {
    PeerConnected { is_spectator: bool, spectators: usize },
    MoveReceived {
        from: Coord,
        to: Coord,
        promotion: Option<PieceKind>,
    },
    ResignReceived { loser: Side },
    ChatReceived { sender: String, text: String },
    Status(String),
}

/// Commands sent from the TUI to `termate-net`.
#[derive(Debug, Clone)]
pub enum P2pCommand {
    SendMove {
        from: Coord,
        to: Coord,
        promotion: Option<PieceKind>,
        uci: String,
    },
    SendResign { loser: Side },
    SendChat { sender: String, text: String },
    Shutdown,
}

pub struct P2pHandle {
    pub ticket: String,
    pub cmd_tx: mpsc::UnboundedSender<P2pCommand>,
    pub evt_rx: mpsc::UnboundedReceiver<P2pEvent>,
}

pub fn encode_ticket(addr: &NodeAddr) -> Result<String, String> {
    let json = serde_json::to_vec(addr).map_err(|e| format!("Ticket serialize error: {e}"))?;
    Ok(format!("termate1_{}", URL_SAFE_NO_PAD.encode(json)))
}

pub fn decode_ticket(ticket: &str) -> Result<NodeAddr, String> {
    let raw = ticket
        .trim()
        .strip_prefix("termate1_")
        .ok_or_else(|| "Geçersiz oda bileti ('termate1_' ile başlamalı)".to_string())?;
    let bytes = URL_SAFE_NO_PAD
        .decode(raw)
        .map_err(|e| format!("Bilet çözülemedi: {e}"))?;
    serde_json::from_slice(&bytes).map_err(|e| format!("Bilet JSON hatası: {e}"))
}

async fn write_msg(send: &mut SendStream, msg: &NetMsg) -> Result<(), String> {
    let payload = serde_json::to_vec(msg).map_err(|e| e.to_string())?;
    let len = (payload.len() as u32).to_be_bytes();
    send.write_all(&len).await.map_err(|e| e.to_string())?;
    send.write_all(&payload).await.map_err(|e| e.to_string())?;
    Ok(())
}

async fn read_msg(recv: &mut RecvStream) -> Result<NetMsg, String> {
    let mut len_buf = [0u8; 4];
    recv.read_exact(&mut len_buf)
        .await
        .map_err(|e| e.to_string())?;
    let len = u32::from_be_bytes(len_buf) as usize;
    if len > 1024 * 1024 {
        return Err("Frame too large".to_string());
    }
    let mut payload = vec![0u8; len];
    recv.read_exact(&mut payload)
        .await
        .map_err(|e| e.to_string())?;
    serde_json::from_slice(&payload).map_err(|e| e.to_string())
}

/// Starts a zero-server encrypted P2P host supporting 1 opponent + N live Spectators.
pub async fn start_host(mode: GameMode, host_side: Side) -> Result<P2pHandle, String> {
    start_host_with_opts(mode, host_side, false).await
}

pub async fn start_host_with_opts(
    mode: GameMode,
    host_side: Side,
    local_only: bool,
) -> Result<P2pHandle, String> {
    let mut builder = Endpoint::builder().alpns(vec![ALPN.to_vec()]);
    if local_only {
        builder = builder.relay_mode(RelayMode::Disabled);
    } else {
        builder = builder.discovery_n0();
    }
    let ep = builder.bind().await.map_err(|e| format!("Endpoint hatası: {e}"))?;

    // Wait briefly for direct/relay addresses to stabilize
    tokio::time::sleep(std::time::Duration::from_millis(120)).await;
    let addr = ep
        .node_addr()
        .await
        .map_err(|e| format!("NodeAddr alınamadı: {e}"))?;
    let ticket = encode_ticket(&addr)?;

    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<P2pCommand>();
    let (evt_tx, evt_rx) = mpsc::unbounded_channel::<P2pEvent>();
    let (bcast_tx, _) = broadcast::channel::<NetMsg>(128);
    let history_uci = Arc::new(Mutex::new(Vec::<String>::new()));
    let spectator_count = Arc::new(Mutex::new(0usize));
    let has_opponent = Arc::new(Mutex::new(false));

    // Task forwarding host commands to all connected peers
    let bcast_cmd = bcast_tx.clone();
    let hist_cmd = history_uci.clone();
    let ep_close = ep.clone();
    tokio::spawn(async move {
        while let Some(cmd) = cmd_rx.recv().await {
            match cmd {
                P2pCommand::SendMove {
                    from,
                    to,
                    promotion,
                    uci,
                } => {
                    hist_cmd.lock().await.push(uci.clone());
                    let _ = bcast_cmd.send(NetMsg::Move {
                        from,
                        to,
                        promotion,
                        uci,
                    });
                }
                P2pCommand::SendResign { loser } => {
                    let _ = bcast_cmd.send(NetMsg::Resign { loser });
                }
                P2pCommand::SendChat { sender, text } => {
                    let _ = bcast_cmd.send(NetMsg::Chat { sender, text });
                }
                P2pCommand::Shutdown => {
                    ep_close.close().await;
                    break;
                }
            }
        }
    });

    // Accept loop for 1 opponent + N spectators
    let guest_side = host_side.opposite();
    tokio::spawn(async move {
        while let Some(incoming) = ep.accept().await {
            let Ok(conn) = incoming.await else {
                continue;
            };
            let evt_tx = evt_tx.clone();
            let bcast_tx = bcast_tx.clone();
            let mut bcast_rx = bcast_tx.subscribe();
            let hist_ref = history_uci.clone();
            let spec_ref = spectator_count.clone();
            let opp_ref = has_opponent.clone();

            tokio::spawn(async move {
                let Ok((mut send, mut recv)) = conn.accept_bi().await else {
                    return;
                };
                let Ok(NetMsg::JoinRequest { as_spectator }) = read_msg(&mut recv).await else {
                    return;
                };

                let assigned = if as_spectator {
                    let mut count = spec_ref.lock().await;
                    *count += 1;
                    let _ = evt_tx.send(P2pEvent::PeerConnected {
                        is_spectator: true,
                        spectators: *count,
                    });
                    None
                } else {
                    let mut taken = opp_ref.lock().await;
                    if *taken {
                        let _ = write_msg(
                            &mut send,
                            &NetMsg::Chat {
                                sender: "Sistem".into(),
                                text: "Oda dolu — izleyici olarak bağlanabilirsiniz.".into(),
                            },
                        )
                        .await;
                        return;
                    }
                    *taken = true;
                    let count = *spec_ref.lock().await;
                    let _ = evt_tx.send(P2pEvent::PeerConnected {
                        is_spectator: false,
                        spectators: count,
                    });
                    Some(guest_side)
                };

                let hist_snapshot = hist_ref.lock().await.clone();
                if write_msg(
                    &mut send,
                    &NetMsg::Welcome {
                        mode,
                        assigned_side: assigned,
                        history_uci: hist_snapshot,
                    },
                )
                .await
                .is_err()
                {
                    return;
                }

                // Writer task: forward broadcasts to this peer
                let writer = tokio::spawn(async move {
                    while let Ok(msg) = bcast_rx.recv().await {
                        if write_msg(&mut send, &msg).await.is_err() {
                            break;
                        }
                    }
                });

                // Reader loop: receive moves/chat from opponent (or chat from spectator)
                while let Ok(msg) = read_msg(&mut recv).await {
                    match msg {
                        NetMsg::Move {
                            from,
                            to,
                            promotion,
                            uci,
                        } if !as_spectator => {
                            hist_ref.lock().await.push(uci.clone());
                            let _ = evt_tx.send(P2pEvent::MoveReceived {
                                from,
                                to,
                                promotion,
                            });
                            let _ = bcast_tx.send(NetMsg::Move {
                                from,
                                to,
                                promotion,
                                uci,
                            });
                        }
                        NetMsg::Resign { loser } if !as_spectator => {
                            let _ = evt_tx.send(P2pEvent::ResignReceived { loser });
                            let _ = bcast_tx.send(NetMsg::Resign { loser });
                        }
                        NetMsg::Chat { sender, text } => {
                            let _ = evt_tx.send(P2pEvent::ChatReceived {
                                sender: sender.clone(),
                                text: text.clone(),
                            });
                            let _ = bcast_tx.send(NetMsg::Chat { sender, text });
                        }
                        _ => {}
                    }
                }
                writer.abort();
            });
        }
    });

    Ok(P2pHandle {
        ticket,
        cmd_tx,
        evt_rx,
    })
}

pub struct ClientJoinInfo {
    pub handle: P2pHandle,
    pub mode: GameMode,
    pub assigned_side: Option<Side>,
    pub history_uci: Vec<String>,
}

/// Connects to a P2P host as an opponent (`as_spectator = false`) or live spectator (`true`).
pub async fn connect_peer(ticket: &str, as_spectator: bool) -> Result<ClientJoinInfo, String> {
    connect_peer_with_opts(ticket, as_spectator, false).await
}

pub async fn connect_peer_with_opts(
    ticket: &str,
    as_spectator: bool,
    local_only: bool,
) -> Result<ClientJoinInfo, String> {
    let remote = decode_ticket(ticket)?;
    let mut builder = Endpoint::builder();
    if local_only {
        builder = builder.relay_mode(RelayMode::Disabled);
    } else {
        builder = builder.discovery_n0();
    }
    let ep = builder.bind().await.map_err(|e| format!("Client bind hatası: {e}"))?;
    let conn = ep
        .connect(remote, ALPN)
        .await
        .map_err(|e| format!("Bağlantı kurulamadı: {e}"))?;
    let (mut send, mut recv) = conn
        .open_bi()
        .await
        .map_err(|e| format!("Stream açılamadı: {e}"))?;

    write_msg(&mut send, &NetMsg::JoinRequest { as_spectator }).await?;
    let welcome = read_msg(&mut recv).await?;
    let (mode, assigned_side, history_uci) = match welcome {
        NetMsg::Welcome {
            mode,
            assigned_side,
            history_uci,
        } => (mode, assigned_side, history_uci),
        _ => return Err("Beklenmeyen sunucu yanıtı".to_string()),
    };

    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<P2pCommand>();
    let (evt_tx, evt_rx) = mpsc::unbounded_channel::<P2pEvent>();

    tokio::spawn(async move {
        let mut send = send;
        let ep_close = ep;
        while let Some(cmd) = cmd_rx.recv().await {
            match cmd {
                P2pCommand::SendMove {
                    from,
                    to,
                    promotion,
                    uci,
                } => {
                    if write_msg(
                        &mut send,
                        &NetMsg::Move {
                            from,
                            to,
                            promotion,
                            uci,
                        },
                    )
                    .await
                    .is_err()
                    {
                        break;
                    }
                }
                P2pCommand::SendResign { loser } => {
                    let _ = write_msg(&mut send, &NetMsg::Resign { loser }).await;
                }
                P2pCommand::SendChat { sender, text } => {
                    let _ = write_msg(&mut send, &NetMsg::Chat { sender, text }).await;
                }
                P2pCommand::Shutdown => {
                    ep_close.close().await;
                    break;
                }
            }
        }
    });

    tokio::spawn(async move {
        while let Ok(msg) = read_msg(&mut recv).await {
            match msg {
                NetMsg::Move {
                    from,
                    to,
                    promotion,
                    ..
                } => {
                    let _ = evt_tx.send(P2pEvent::MoveReceived {
                        from,
                        to,
                        promotion,
                    });
                }
                NetMsg::Resign { loser } => {
                    let _ = evt_tx.send(P2pEvent::ResignReceived { loser });
                }
                NetMsg::Chat { sender, text } => {
                    let _ = evt_tx.send(P2pEvent::ChatReceived { sender, text });
                }
                _ => {}
            }
        }
        let _ = evt_tx.send(P2pEvent::Status("P2P bağlantısı kapandı".into()));
    });

    Ok(ClientJoinInfo {
        handle: P2pHandle {
            ticket: ticket.to_string(),
            cmd_tx,
            evt_rx,
        },
        mode,
        assigned_side,
        history_uci,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn p2p_host_player_and_spectator_exchange_move_and_chat() {
        let mut host = start_host_with_opts(GameMode::Classic, Side::White, true)
            .await
            .unwrap();
        let ticket = host.ticket.clone();

        let mut player = connect_peer_with_opts(&ticket, false, true).await.unwrap();
        assert_eq!(player.mode, GameMode::Classic);
        assert_eq!(player.assigned_side, Some(Side::Black));

        let mut spectator = connect_peer_with_opts(&ticket, true, true).await.unwrap();
        assert_eq!(spectator.assigned_side, None);

        // Host sends e2->e4
        let e2 = Coord::from_algebraic("e2").unwrap();
        let e4 = Coord::from_algebraic("e4").unwrap();
        host.cmd_tx
            .send(P2pCommand::SendMove {
                from: e2,
                to: e4,
                promotion: None,
                uci: "e2e4".into(),
            })
            .unwrap();

        // Player receives e2->e4
        let mut got_move_player = false;
        for _ in 0..10 {
            if let Ok(Some(P2pEvent::MoveReceived { from, to, .. })) =
                tokio::time::timeout(std::time::Duration::from_secs(2), player.handle.evt_rx.recv())
                    .await
            {
                assert_eq!(from, e2);
                assert_eq!(to, e4);
                got_move_player = true;
                break;
            }
        }
        assert!(got_move_player);

        // Spectator receives e2->e4 too
        let mut got_move_spec = false;
        for _ in 0..10 {
            if let Ok(Some(P2pEvent::MoveReceived { from, to, .. })) = tokio::time::timeout(
                std::time::Duration::from_secs(2),
                spectator.handle.evt_rx.recv(),
            )
            .await
            {
                assert_eq!(from, e2);
                assert_eq!(to, e4);
                got_move_spec = true;
                break;
            }
        }
        assert!(got_move_spec);

        // Player sends chat back to Host
        player
            .handle
            .cmd_tx
            .send(P2pCommand::SendChat {
                sender: "Siyah".into(),
                text: "Selam!".into(),
            })
            .unwrap();

        let mut got_chat_host = false;
        for _ in 0..10 {
            if let Ok(Some(P2pEvent::ChatReceived { text, .. })) =
                tokio::time::timeout(std::time::Duration::from_secs(2), host.evt_rx.recv()).await
            {
                if text == "Selam!" {
                    got_chat_host = true;
                    break;
                }
            }
        }
        assert!(got_chat_host);

        let _ = host.cmd_tx.send(P2pCommand::Shutdown);
        let _ = player.handle.cmd_tx.send(P2pCommand::Shutdown);
        let _ = spectator.handle.cmd_tx.send(P2pCommand::Shutdown);
    }
}
