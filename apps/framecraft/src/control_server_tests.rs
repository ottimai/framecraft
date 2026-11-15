use std::io::Read;
use std::net::Shutdown;
use std::sync::mpsc;
use std::time::Instant;

use super::*;

fn pair() -> (TcpStream, TcpStream) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    client.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    client.set_write_timeout(Some(Duration::from_secs(5))).unwrap();
    (client, listener.accept().unwrap().0)
}

fn queue() -> Queue {
    Arc::new(Mutex::new(Vec::new()))
}

fn context() -> CtxSlot {
    Arc::new(Mutex::new(None))
}

fn reply(reader: &mut BufReader<TcpStream>) -> Value {
    let mut line = String::new();
    assert!(reader.read_line(&mut line).unwrap() > 0);
    serde_json::from_str(&line).unwrap()
}

/// A `ui.inspect` request with a throwaway reply channel.
fn request() -> ControlRequest {
    ControlRequest::new(json!(0), "ui.inspect", json!({}), mpsc::channel().0)
}

/// The first request the server queues.
fn queued(pending: &Queue) -> ControlRequest {
    let start = Instant::now();
    loop {
        if let Some(r) = pending.lock().unwrap().pop() {
            return r;
        }
        assert!(start.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn an_oversized_unterminated_line_is_refused_without_dispatch() {
    let (mut client, server) = pair();
    let pending = queue();
    let q = pending.clone();
    let worker = std::thread::spawn(move || serve(server, q, context(), Duration::from_secs(5)));
    std::io::copy(&mut std::io::repeat(b' ').take((MAX_LINE + 1) as u64), &mut client).unwrap();
    let mut reader = BufReader::new(client);
    assert_eq!(reply(&mut reader), json!({"id": null, "ok": false, "error": "message too large"}));
    assert_eq!(reader.read(&mut [0]).unwrap(), 0);
    worker.join().unwrap().unwrap();
    assert!(pending.lock().unwrap().is_empty());
}

#[test]
fn requests_keep_their_ids_and_parameters() {
    let (mut client, server) = pair();
    let pending = queue();
    let q = pending.clone();
    let worker = std::thread::spawn(move || serve(server, q, context(), Duration::from_secs(5)));
    client.write_all(b"\r\n{\"id\":\"t\",\"method\":\"engine.execute\",\"params\":{\"command\":\"position.add\"}}\r\n").unwrap();
    let mut reader = BufReader::new(client);
    let r = queued(&pending);
    assert_eq!(r.id, "t");
    assert_eq!(r.method, "engine.execute");
    assert_eq!(r.params, json!({"command": "position.add"}));
    r.reply.send(ControlReply { id: r.id, result: Ok(json!({"id": 42})) }).unwrap();
    assert_eq!(reply(&mut reader), json!({"id": "t", "ok": true, "result": {"id": 42}}));

    // An error reply.
    reader.get_mut().write_all(b"{\"id\":2,\"method\":\"nope\"}\n").unwrap();
    let r = queued(&pending);
    assert_eq!(r.params, json!({}), "missing params are empty");
    r.reply.send(ControlReply { id: r.id, result: Err("unknown method `nope`".into()) }).unwrap();
    assert_eq!(reply(&mut reader), json!({"id": 2, "ok": false, "error": "unknown method `nope`"}));
    reader.get_ref().shutdown(Shutdown::Write).unwrap();
    worker.join().unwrap().unwrap();
}

#[test]
fn a_line_that_is_not_json_ends_the_connection_before_anything_after_it_runs() {
    let (mut client, server) = pair();
    let pending = queue();
    let q = pending.clone();
    let worker = std::thread::spawn(move || serve(server, q, context(), Duration::from_secs(5)));
    let body = "{\"id\":1,\"method\":\"engine.execute\",\"params\":{\"command\":\"file.save\"}}\n";
    let http = format!("POST / HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n{body}", body.len());
    client.write_all(http.as_bytes()).unwrap();
    let mut reader = BufReader::new(client);
    assert_eq!(reply(&mut reader)["ok"], false);
    assert_eq!(reader.read(&mut [0]).unwrap(), 0, "the connection is closed");
    worker.join().unwrap().unwrap();
    assert!(pending.lock().unwrap().is_empty(), "nothing was dispatched");
}

#[test]
fn invalid_utf8_ends_the_connection() {
    let (mut client, server) = pair();
    let pending = queue();
    let q = pending.clone();
    let worker = std::thread::spawn(move || serve(server, q, context(), Duration::from_secs(5)));
    client.write_all(b"\xff\xfe{}\n").unwrap();
    assert_eq!(client.read(&mut [0]).unwrap(), 0);
    worker.join().unwrap().unwrap();
    assert!(pending.lock().unwrap().is_empty());
}

#[test]
fn a_full_queue_refuses_before_dispatch_and_the_ui_queue_stays_bounded() {
    let (mut client, server) = pair();
    let pending = queue();
    pending.lock().unwrap().extend((0..MAX_QUEUED_REQUESTS).map(|_| request()));
    let mut ui_queue: std::collections::VecDeque<_> = (0..MAX_QUEUED_REQUESTS - 1).map(|_| request()).collect();
    drain_queue(&pending, &mut ui_queue);
    assert_eq!(ui_queue.len(), MAX_QUEUED_REQUESTS);
    assert_eq!(pending.lock().unwrap().len(), MAX_QUEUED_REQUESTS - 1);
    pending.lock().unwrap().push(request());
    drain_queue(&pending, &mut ui_queue);
    assert_eq!(pending.lock().unwrap().len(), MAX_QUEUED_REQUESTS);
    let q = pending.clone();
    let worker = std::thread::spawn(move || serve(server, q, context(), Duration::from_secs(5)));
    client.write_all(b"{\"id\":1,\"method\":\"engine.execute\"}\n").unwrap();
    let mut reader = BufReader::new(client);
    assert_eq!(reply(&mut reader), json!({"id": 1, "ok": false, "error": "control request queue is full"}));
    assert_eq!(pending.lock().unwrap().len(), MAX_QUEUED_REQUESTS);
    ui_queue.clear();
    drain_queue(&pending, &mut ui_queue);
    assert_eq!(ui_queue.len(), MAX_QUEUED_REQUESTS);
    assert!(pending.lock().unwrap().is_empty());
    reader.get_ref().shutdown(Shutdown::Write).unwrap();
    worker.join().unwrap().unwrap();
}

#[test]
fn cancelled_requests_leave_both_queues() {
    let pending = queue();
    let gone = request();
    gone.state.cancel_if_open();
    pending.lock().unwrap().extend([gone, request()]);
    let stale = request();
    stale.state.cancel_if_open();
    let mut ui_queue = std::collections::VecDeque::from([stale]);
    drain_queue(&pending, &mut ui_queue);
    assert_eq!(ui_queue.len(), 1);
    assert!(!ui_queue[0].is_cancelled());
}

/// A commit that writes its file and queues its reply wins the gate: the timeout branch takes
/// that reply and leaves the state `Replied`.
#[test]
fn a_committed_reply_wins_over_the_transport_timeout() {
    let gate = RequestGate::new();
    let (tx, rx) = mpsc::channel();
    let committed = gate.commit(|| tx.send(ControlReply { id: json!(7), result: Ok(json!({"path": "shot.png"})) }).unwrap());
    assert!(committed.is_some());
    let reply = after_timeout(&rx, &gate).unwrap();
    assert_eq!(reply.id, json!(7));
    assert_eq!(gate.state(), RequestState::Replied, "the timeout must not overwrite a commit");
}

#[test]
fn a_timeout_cancels_an_open_request() {
    let gate = RequestGate::new();
    let (_tx, rx) = mpsc::channel::<ControlReply>();
    assert_eq!(wait_for_reply(&rx, &gate, Duration::ZERO).err(), Some(WaitFailure::Timeout));
    assert_eq!(gate.state(), RequestState::Cancelled, "nothing may write after the timeout");
}

#[test]
fn a_disconnected_reply_channel_is_not_a_timeout() {
    let gate = RequestGate::new();
    let (tx, rx) = mpsc::channel::<ControlReply>();
    drop(tx);
    assert_eq!(wait_for_reply(&rx, &gate, Duration::from_secs(1)).err(), Some(WaitFailure::Disconnected));
    assert_eq!(gate.state(), RequestState::Open, "a closed app is not a cancel decision");
    assert!(timeout_message(&WaitFailure::Disconnected, false, TIMEOUT).contains("closed"));
}

/// A request the UI already started can't be cancelled: its timeout says it will still take
/// effect, and a reply that made it is the truth.
#[test]
fn a_started_request_times_out_as_still_running() {
    let gate = RequestGate::new();
    assert!(gate.start());
    let (tx, rx) = mpsc::channel::<ControlReply>();
    let failure = wait_for_reply(&rx, &gate, Duration::ZERO).err().unwrap();
    assert_eq!(failure, WaitFailure::StillRunning);
    assert_eq!(gate.state(), RequestState::Running);
    let message = timeout_message(&failure, false, Duration::from_secs(60));
    assert!(message.contains("will take effect") && !message.contains("window"), "{message}");
    tx.send(ControlReply { id: json!(3), result: Ok(json!({"done": true})) }).unwrap();
    assert_eq!(wait_for_reply(&rx, &gate, Duration::ZERO).unwrap().id, json!(3));
}

/// A request the transport gave up on before the UI started it never starts; only requests that
/// need a drawn frame blame the window.
#[test]
fn a_request_cancelled_before_it_started_never_runs() {
    let gate = RequestGate::new();
    let (_tx, rx) = mpsc::channel::<ControlReply>();
    let failure = wait_for_reply(&rx, &gate, Duration::ZERO).err().unwrap();
    assert_eq!(failure, WaitFailure::Timeout);
    assert!(!gate.start(), "the UI must not run a cancelled request");
    let message = |frame| timeout_message(&failure, frame, Duration::from_secs(60));
    assert!(message(false).contains("not applied"));
    assert!(!message(false).contains("window on screen"));
    assert!(message(true).contains("window on screen"));
}

#[test]
fn a_request_sets_its_own_timeout_within_the_cap() {
    let default = Duration::from_secs(60);
    let wait = |v: Value| request_timeout(&v, default);
    assert_eq!(wait(json!({"id": 1, "method": "engine.execute"})), default);
    assert_eq!(wait(json!({"timeoutMs": 300_000})), Duration::from_secs(300));
    assert_eq!(wait(json!({"timeoutMs": 500})), Duration::from_millis(500));
    assert_eq!(wait(json!({"timeoutMs": u64::MAX})), MAX_TIMEOUT, "never unbounded");
    for junk in [json!({"timeoutMs": "600000"}), json!({"timeoutMs": -1}), json!({"timeoutMs": 1.5}), json!({"timeoutMs": null})] {
        assert_eq!(wait(junk), default);
    }
}

#[test]
fn a_timeout_names_the_wait_the_request_asked_for() {
    let (mut client, server) = pair();
    let worker = std::thread::spawn(move || serve(server, queue(), context(), Duration::from_secs(5)));
    client.write_all(b"{\"id\":2,\"method\":\"ui.inspect\",\"timeoutMs\":100}\n").unwrap();
    let mut reader = BufReader::new(client);
    let error = reply(&mut reader)["error"].as_str().unwrap().to_string();
    assert!(error.contains("after 1 s") && error.contains("not applied"), "{error}");
    reader.get_ref().shutdown(Shutdown::Write).unwrap();
    worker.join().unwrap().unwrap();
}

#[test]
fn idle_and_partial_line_connections_expire() {
    for bytes in [b"".as_slice(), b"{\"id\":"] {
        let (mut client, server) = pair();
        let (done, finished) = mpsc::channel();
        let pending = queue();
        let q = pending.clone();
        let worker = std::thread::spawn(move || done.send(serve(server, q, context(), Duration::from_millis(50))));
        client.write_all(bytes).unwrap();
        let err = finished.recv_timeout(Duration::from_secs(5)).unwrap().unwrap_err();
        assert!(matches!(err.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut));
        assert!(pending.lock().unwrap().is_empty());
        worker.join().unwrap().unwrap();
    }
}

#[test]
fn a_failed_accept_waits_before_the_next() {
    let failed = || Err(std::io::Error::other("no file descriptors left"));
    let incoming = vec![failed(), Ok(1), failed(), failed(), Ok(2)];
    let mut waits = 0;
    let connections: Vec<i32> = accepted(incoming.into_iter(), || waits += 1).collect();
    assert_eq!(connections, [1, 2]);
    assert_eq!(waits, 3);
}

#[test]
fn the_connection_limit_refuses_extra_clients_and_reuses_finished_slots() {
    let pending = queue();
    let ctx = context();
    let mut workers = Vec::new();
    let mut clients = Vec::new();
    for _ in 0..MAX_CONNECTIONS {
        let (client, server) = pair();
        spawn_connection(server, pending.clone(), ctx.clone(), &mut workers, Duration::from_secs(5));
        clients.push(client);
    }
    assert_eq!(workers.len(), MAX_CONNECTIONS);
    let (mut extra, server) = pair();
    spawn_connection(server, pending.clone(), ctx.clone(), &mut workers, Duration::from_secs(5));
    assert_eq!(extra.read(&mut [0]).unwrap(), 0);
    assert_eq!(workers.len(), MAX_CONNECTIONS);
    for client in clients {
        client.shutdown(Shutdown::Both).unwrap();
    }
    let start = Instant::now();
    while workers.iter().any(|worker| !worker.is_finished()) {
        assert!(start.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(1));
    }
    let (mut client, server) = pair();
    spawn_connection(server, pending, ctx, &mut workers, Duration::from_secs(5));
    assert_eq!(workers.len(), 1);
    client.write_all(b"invalid\n").unwrap();
    assert_eq!(reply(&mut BufReader::new(client.try_clone().unwrap()))["ok"], false);
    let _ = client.shutdown(Shutdown::Both);
    workers.pop().unwrap().join().unwrap();
}
