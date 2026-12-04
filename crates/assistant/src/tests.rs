use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use serde_json::{Value, json};

use super::*;

fn config(endpoint: &str, key: &str) -> Config {
    Config { endpoint: endpoint.into(), model: DEFAULT_MODEL.into(), key: key.into() }
}

#[test]
fn the_default_is_deepseek_v4_1_flash_on_openrouter() {
    let c = Config::default();
    assert_eq!(c.url().unwrap(), "https://openrouter.ai/api/v1/chat/completions");
    assert_eq!(c.model().unwrap(), "deepseek/deepseek-v4.1-flash");
    assert_eq!(c.host(), "openrouter.ai");
    assert!(!c.is_local());
}

#[test]
fn endpoints_are_https_or_this_computer() {
    let url = |e: &str| config(e, "k").url();
    assert_eq!(url("https://api.openai.com/v1/").unwrap(), "https://api.openai.com/v1/chat/completions");
    assert_eq!(url(" https://x.example/v1/chat/completions ").unwrap(), "https://x.example/v1/chat/completions");
    assert_eq!(url("http://localhost:11434/v1").unwrap(), "http://localhost:11434/v1/chat/completions");
    assert_eq!(url("http://127.0.0.1:1234/v1").unwrap(), "http://127.0.0.1:1234/v1/chat/completions");
    assert_eq!(url("http://[::1]:8080/v1").unwrap(), "http://[::1]:8080/v1/chat/completions");
    assert!(config("http://localhost:11434/v1", "").is_local());
    for bad in [
        "",
        "   ",
        "http://example.com/v1",
        "http://localhost.example.com/v1",
        "ftp://x/v1",
        "openrouter.ai/api/v1",
        "https://",
        "https:///v1",
        "https://a b/v1",
        "https://x/\"v1",
    ] {
        assert!(matches!(url(bad), Err(Error::Setup(_))), "{bad:?}");
    }
    assert!(url(&format!("https://{}", "a".repeat(600))).is_err());
}

#[test]
fn keys_and_models_are_checked() {
    assert_eq!(config(DEFAULT_ENDPOINT, " sk-or-v1-abc_DEF.123 ").key().unwrap(), "sk-or-v1-abc_DEF.123");
    assert_eq!(config(DEFAULT_ENDPOINT, "").key().unwrap(), "");
    for bad in ["a b", "a\"b", "a\\b", "a\nheader = \"X: y\"", "é"] {
        assert!(config(DEFAULT_ENDPOINT, bad).key().is_err(), "{bad:?}");
    }
    for bad in [" ", "a\nb"] {
        assert!(Config { model: bad.into(), ..Config::default() }.model().is_err(), "{bad:?}");
    }
}

#[test]
fn the_key_is_never_printed() {
    let c = config(DEFAULT_ENDPOINT, "sk-secret-123");
    let shown = format!("{c:?}");
    assert!(!shown.contains("sk-secret"), "{shown}");
    assert!(shown.contains("(set)"));
}

#[test]
fn a_text_reply_is_read() {
    let body = br#"{"id":"gen-1","model":"deepseek/deepseek-v4.1-flash","choices":[{"index":0,"message":{"role":"assistant","content":"Ciao!"},"finish_reason":"stop"}],"usage":{"prompt_tokens":12,"completion_tokens":3,"cost":0.00001}}"#;
    let r = Reply::parse(body).unwrap();
    assert_eq!(r.message.role, Role::Assistant);
    assert_eq!(r.message.content, "Ciao!");
    assert!(r.message.tool_calls.is_empty());
    assert_eq!(r.finish, "stop");
    assert_eq!(r.model, "deepseek/deepseek-v4.1-flash");
    assert_eq!(r.usage, Some(Usage { prompt_tokens: 12, completion_tokens: 3, cost: Some(0.00001) }));
}

#[test]
fn tool_calls_are_read_whatever_shape_their_arguments_take() {
    let body = json!({"choices": [{"message": {"role": "assistant", "content": null, "tool_calls": [
        {"id": "call_a", "type": "function", "function": {"name": "run_command", "arguments": "{\"command\":\"job.info\"}"}},
        {"type": "function", "function": {"name": "run_command", "arguments": {"command": "position.list"}}},
        {"id": "", "function": {"name": "run_command"}}
    ]}, "finish_reason": "tool_calls"}]});
    let r = Reply::parse(body.to_string().as_bytes()).unwrap();
    let calls = &r.message.tool_calls;
    assert_eq!(calls.len(), 3);
    assert_eq!((calls[0].id.as_str(), calls[0].arguments.as_str()), ("call_a", "{\"command\":\"job.info\"}"));
    assert_eq!(calls[1].id, "call_1", "a call without an id gets one");
    assert_eq!(serde_json::from_str::<Value>(&calls[1].arguments).unwrap(), json!({"command": "position.list"}));
    assert_eq!((calls[2].id.as_str(), calls[2].arguments.as_str()), ("call_2", "{}"));
    assert_eq!(r.message.content, "");
}

#[test]
fn text_in_parts_and_reasoning_are_kept() {
    let body = json!({"choices": [{"message": {"role": "assistant", "content": [{"type": "text", "text": "Fatto"}, {"type": "text", "text": "."}],
        "reasoning": "thinking…", "reasoning_details": [{"type": "reasoning.text", "text": "thinking…"}], "refusal": null}}]});
    let r = Reply::parse(body.to_string().as_bytes()).unwrap();
    assert_eq!(r.message.content, "Fatto.");
    assert_eq!(r.message.extra.keys().collect::<Vec<_>>(), ["reasoning", "reasoning_details"]);
    let sent = r.message.to_json();
    assert_eq!(sent["reasoning_details"][0]["text"], "thinking…", "the reasoning goes back as it came");
    assert!(sent.get("refusal").is_none());
}

#[test]
fn replies_that_are_not_completions_are_refused() {
    assert!(matches!(Reply::parse(b"<html>"), Err(Error::BadReply(_))));
    assert!(matches!(Reply::parse(b"{}"), Err(Error::BadReply(_))));
    assert!(matches!(Reply::parse(br#"{"choices":[]}"#), Err(Error::BadReply(_))));
    assert!(matches!(Reply::parse(br#"{"choices":[{"text":"x"}]}"#), Err(Error::BadReply(_))));
    let nameless = json!({"choices": [{"message": {"tool_calls": [{"function": {"name": ""}}]}}]});
    assert!(matches!(Reply::parse(nameless.to_string().as_bytes()), Err(Error::BadReply(_))));
    let many: Vec<Value> = (0..65).map(|i| json!({"id": format!("c{i}"), "function": {"name": "f", "arguments": "{}"}})).collect();
    let many = json!({"choices": [{"message": {"tool_calls": many}}]});
    assert!(matches!(Reply::parse(many.to_string().as_bytes()), Err(Error::BadReply(_))));
    let err = br#"{"error":{"message":"Rate limit exceeded","code":429}}"#;
    assert_eq!(Reply::parse(err), Err(Error::Http { status: 200, message: "Rate limit exceeded".into() }));
}

#[test]
fn error_bodies_give_their_message() {
    assert_eq!(error_message(br#"{"error":{"message":"No auth credentials found","code":401}}"#), "No auth credentials found");
    assert_eq!(error_message(br#"{"error":"model not found"}"#), "model not found");
    assert_eq!(error_message(br#"{"message":"Bad request"}"#), "Bad request");
    assert_eq!(
        error_message(br#"{"error":{"message":"Provider returned error","metadata":{"raw":"tools are not supported"}}}"#),
        "Provider returned error (tools are not supported)"
    );
    assert_eq!(error_message(b"Bad\r\nGateway"), "Bad Gateway");
    let long = error_message("x".repeat(5000).as_bytes());
    assert_eq!(long.chars().count(), 401);
}

fn tool() -> Tool {
    Tool { name: "run_command".into(), description: "Run a command".into(), parameters: json!({"type": "object"}) }
}

#[test]
fn the_request_carries_the_instructions_the_conversation_and_the_tools() {
    let mut chat = Chat::default();
    chat.push_user("Aggiungi una finestra 1200×1400");
    let mut m = Message::assistant("");
    m.tool_calls.push(ToolCall { id: "c1".into(), name: "run_command".into(), arguments: "{}".into() });
    chat.messages.push(m);
    chat.push_tool_result("c1", "{\"ok\":true}");
    let body = chat.request("m", "You help.", &[tool()]);
    assert_eq!(body["model"], "m");
    assert_eq!(body["stream"], false);
    assert_eq!(body["tool_choice"], "auto");
    assert_eq!(
        body["tools"][0],
        json!({"type": "function", "function": {"name": "run_command", "description": "Run a command", "parameters": {"type": "object"}}})
    );
    let msgs = body["messages"].as_array().unwrap();
    assert_eq!(msgs[0], json!({"role": "system", "content": "You help."}));
    assert_eq!(msgs[1], json!({"role": "user", "content": "Aggiungi una finestra 1200×1400"}));
    assert_eq!(
        msgs[2],
        json!({"role": "assistant", "content": null, "tool_calls": [{"id": "c1", "type": "function", "function": {"name": "run_command", "arguments": "{}"}}]})
    );
    assert_eq!(msgs[3], json!({"role": "tool", "tool_call_id": "c1", "content": "{\"ok\":true}"}));
    let plain = Chat::default().request("m", "s", &[]);
    assert!(plain.get("tools").is_none() && plain.get("tool_choice").is_none());
}

#[test]
fn stopped_calls_get_a_result_so_the_conversation_goes_on() {
    let mut chat = Chat::default();
    chat.push_user("go");
    let mut m = Message::assistant("");
    for id in ["a", "b", "c"] {
        m.tool_calls.push(ToolCall { id: id.into(), name: "run_command".into(), arguments: "{}".into() });
    }
    chat.messages.push(m);
    chat.push_tool_result("a", "done");
    assert_eq!(chat.unanswered().iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["b", "c"]);
    chat.close_calls("not run: stopped");
    assert!(chat.unanswered().is_empty());
    assert_eq!(chat.messages.len(), 5);
    assert_eq!(chat.messages[4].content, "not run: stopped");
}

#[test]
fn trimming_drops_the_oldest_exchanges_and_keeps_the_last() {
    let mut chat = Chat::default();
    for i in 0..5 {
        chat.push_user(&format!("question {i} {}", "x".repeat(100)));
        chat.messages.push(Message::assistant(&"y".repeat(100)));
    }
    chat.trim(500);
    assert_eq!(chat.messages.first().unwrap().content.get(..10), Some("question 3"));
    assert_eq!(chat.messages.len(), 4);
    chat.trim(10);
    assert_eq!(chat.messages.len(), 2, "the last exchange stays whole");
    assert_eq!(chat.messages[0].role, Role::User);
}

/// Answers every request with `status` and `body`, keeping what it was sent.
struct Fake {
    status: u16,
    body: String,
    sent: Mutex<Vec<(String, String, Value)>>,
}

impl Fake {
    fn new(status: u16, body: &str) -> Fake {
        Fake { status, body: body.into(), sent: Mutex::new(Vec::new()) }
    }
}

impl Transport for Fake {
    fn post(&self, url: &str, key: &str, body: &[u8], _cancel: &AtomicBool) -> Result<Response, Error> {
        self.sent.lock().unwrap().push((url.into(), key.into(), serde_json::from_slice(body).unwrap()));
        Ok(Response { status: self.status, body: self.body.clone().into_bytes() })
    }
}

const HELLO: &str = r#"{"choices":[{"message":{"role":"assistant","content":"Ciao"},"finish_reason":"stop"}]}"#;

#[test]
fn complete_sends_the_body_to_the_endpoint_with_the_key() {
    let fake = Fake::new(200, HELLO);
    let body = json!({"model": "m", "messages": []});
    let r = complete(&fake, &config(DEFAULT_ENDPOINT, "sk-1"), &body, &AtomicBool::new(false)).unwrap();
    assert_eq!(r.message.content, "Ciao");
    let sent = fake.sent.lock().unwrap();
    assert_eq!(sent[0], ("https://openrouter.ai/api/v1/chat/completions".to_string(), "sk-1".to_string(), body));
}

#[test]
fn complete_needs_a_key_except_on_this_computer() {
    let fake = Fake::new(200, HELLO);
    let none = AtomicBool::new(false);
    assert_eq!(complete(&fake, &config(DEFAULT_ENDPOINT, ""), &json!({}), &none), Err(Error::NoKey));
    assert!(fake.sent.lock().unwrap().is_empty(), "nothing was sent");
    assert!(complete(&fake, &config("http://localhost:11434/v1", ""), &json!({}), &none).is_ok());
    assert!(matches!(complete(&fake, &config("http://example.com/v1", "k"), &json!({}), &none), Err(Error::Setup(_))));
}

#[test]
fn complete_turns_an_http_error_into_its_message() {
    let fake = Fake::new(401, r#"{"error":{"message":"No auth credentials found","code":401}}"#);
    let e = complete(&fake, &config(DEFAULT_ENDPOINT, "bad"), &json!({}), &AtomicBool::new(false)).unwrap_err();
    assert_eq!(e, Error::Http { status: 401, message: "No auth credentials found".into() });
    assert_eq!(e.to_string(), "the server answered HTTP 401: No auth credentials found");
    assert_eq!(complete(&fake, &config(DEFAULT_ENDPOINT, "k"), &json!({}), &AtomicBool::new(true)), Err(Error::Cancelled));
}

#[test]
fn without_a_transport_nothing_is_sent() {
    let e = complete(&NoTransport, &config(DEFAULT_ENDPOINT, "k"), &json!({}), &AtomicBool::new(false));
    assert_eq!(e, Err(Error::Unavailable));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_started_request_is_polled_until_it_answers() {
    let fake: std::sync::Arc<dyn Transport> = std::sync::Arc::new(Fake::new(200, HELLO));
    let p = start(fake, config(DEFAULT_ENDPOINT, "k"), json!({}));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let reply = loop {
        if let Some(r) = p.poll() {
            break r;
        }
        assert!(std::time::Instant::now() < deadline, "no answer");
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    assert_eq!(reply.unwrap().message.content, "Ciao");
}

#[cfg(not(target_arch = "wasm32"))]
mod with_curl {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::AtomicBool;

    use super::super::curl::{failure, quote, split_status};
    use super::super::*;

    #[test]
    fn the_configuration_quotes_the_body_and_carries_the_key() {
        assert_eq!(quote(r#"{"a":"b\"c\\d"}"#), r#"{\"a\":\"b\\\"c\\\\d\"}"#);
        assert_eq!(quote("a\nb\tc\rd"), "a\\nb\\tc\\rd");
        let c = Curl::config("sk-1", br#"{"x":1}"#);
        assert_eq!(c, "header = \"Content-Type: application/json\"\nheader = \"Authorization: Bearer sk-1\"\ndata-binary = \"{\\\"x\\\":1}\"\n");
        assert!(!Curl::config("", b"{}").contains("Authorization"), "a local server gets no key header");
        let args: Vec<String> =
            Curl::args("https://openrouter.ai/api/v1/chat/completions").iter().map(|a| a.to_string_lossy().into_owned()).collect();
        assert!(!args.iter().any(|a| a.contains("Bearer")), "the key is never on the command line");
        assert!(!args.iter().any(|a| a == "--location"), "a redirect could take the key elsewhere");
        assert!(args.windows(2).any(|w| w == ["--proto", "=https"]));
        let local: Vec<String> = Curl::args("http://localhost:1234/v1/chat/completions").iter().map(|a| a.to_string_lossy().into_owned()).collect();
        assert!(local.windows(2).any(|w| w == ["--proto", "=http,https"]));
    }

    #[test]
    fn the_status_follows_the_body() {
        assert_eq!(split_status(b"{\"a\":1}\n200".to_vec()), Ok(Response { status: 200, body: b"{\"a\":1}".to_vec() }));
        assert_eq!(split_status(b"line\nline\n404".to_vec()), Ok(Response { status: 404, body: b"line\nline".to_vec() }));
        assert!(split_status(b"200".to_vec()).is_err());
        assert!(split_status(b"x\nabc".to_vec()).is_err());
        assert!(matches!(split_status(b"\n000".to_vec()), Err(Error::Fetch(_))));
        assert_eq!(failure(Some(6), b""), Error::Fetch("the server's name could not be resolved (offline?)".into()));
        assert_eq!(
            failure(Some(7), b"curl: (7) Failed to connect"),
            Error::Fetch("the server could not be reached (curl: (7) Failed to connect)".into())
        );
    }

    /// Serve one request on this computer: answer `status` and `body`, and return the request's
    /// head and body.
    fn serve_once(status: u16, body: &'static str) -> (String, std::thread::JoinHandle<(String, Vec<u8>)>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}/v1/chat/completions", listener.local_addr().unwrap().port());
        let handle = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut head = String::new();
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line == "\r\n" || line.is_empty() {
                    break;
                }
                head.push_str(&line);
            }
            let lower = head.to_ascii_lowercase();
            let len: usize = lower.lines().find_map(|l| l.strip_prefix("content-length:")).map_or(0, |v| v.trim().parse().unwrap());
            let mut out = stream;
            if lower.contains("expect: 100-continue") {
                out.write_all(b"HTTP/1.1 100 Continue\r\n\r\n").unwrap();
            }
            let mut got = vec![0u8; len];
            reader.read_exact(&mut got).unwrap();
            let reply =
                format!("HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            out.write_all(reply.as_bytes()).unwrap();
            (head, got)
        });
        (url, handle)
    }

    /// Whether this computer has the curl the assistant runs.
    fn has_curl() -> bool {
        let program = if cfg!(windows) { "curl.exe" } else { "curl" };
        std::process::Command::new(program).arg("--version").output().is_ok_and(|o| o.status.success())
    }

    #[test]
    fn curl_sends_a_large_body_unchanged_and_the_key_as_a_header() {
        if !has_curl() {
            eprintln!("no curl here: skipped");
            return;
        }
        let (url, server) = serve_once(200, r#"{"choices":[{"message":{"role":"assistant","content":"ok"}}]}"#);
        // Quotes, backslashes, escapes, accents and a size past any line limit.
        let text = format!("{}\"\\ \\n àèìòù € 1200×1400 {}", "a".repeat(1_500_000), "z".repeat(10));
        let body = serde_json::to_vec(&serde_json::json!({"messages": [{"role": "user", "content": text}]})).unwrap();
        let r = Curl::new().post(&url, "sk-test-123", &body, &AtomicBool::new(false)).unwrap();
        assert_eq!(r.status, 200);
        assert!(Reply::parse(&r.body).is_ok());
        let (head, got) = server.join().unwrap();
        assert!(head.starts_with("POST /v1/chat/completions HTTP/1.1"), "{head}");
        assert!(head.contains("Authorization: Bearer sk-test-123\r\n"), "{head}");
        assert!(head.contains("Content-Type: application/json\r\n"), "{head}");
        assert!(got == body, "the body arrived changed ({} bytes sent, {} received)", body.len(), got.len());
    }

    #[test]
    fn curl_reports_the_status_of_an_error() {
        if !has_curl() {
            eprintln!("no curl here: skipped");
            return;
        }
        let (url, server) = serve_once(429, r#"{"error":{"message":"Rate limit exceeded"}}"#);
        let r = Curl::new().post(&url, "", b"{}", &AtomicBool::new(false)).unwrap();
        assert_eq!(r.status, 429);
        assert_eq!(chat::error_message(&r.body), "Rate limit exceeded");
        let (head, _) = server.join().unwrap();
        assert!(!head.contains("Authorization"), "no key, no header: {head}");
    }

    #[test]
    fn curl_says_when_nothing_answers() {
        if !has_curl() {
            eprintln!("no curl here: skipped");
            return;
        }
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let e = Curl::new().post(&format!("http://127.0.0.1:{port}/v1/chat/completions"), "", b"{}", &AtomicBool::new(false)).unwrap_err();
        assert!(matches!(&e, Error::Fetch(m) if m.starts_with("the server could not be reached")), "{e:?}");
    }
}
