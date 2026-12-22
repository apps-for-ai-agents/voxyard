use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use voxyard_core::json::Json;

struct Server {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    next: i64,
}

impl Server {
    fn start() -> Server {
        let mut child = Command::new(env!("CARGO_BIN_EXE_voxyard")).arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("start voxyard mcp");
        let input = child.stdin.take().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        Server { child, input, output, next: 0 }
    }

    fn send(&mut self, method: &str, params: Json, notify: bool) -> Option<Json> {
        let mut msg = Json::obj().set("jsonrpc", "2.0").set("method", method).set("params", params);
        if !notify {
            self.next += 1;
            msg = msg.set("id", self.next);
        }
        let mut line = String::new();
        msg.write(&mut line);
        line.push_str("\r\n");
        self.input.write_all(line.as_bytes()).unwrap();
        self.input.flush().unwrap();
        if notify {
            return None;
        }
        let mut reply = String::new();
        self.output.read_line(&mut reply).unwrap();
        let reply = Json::parse(reply.trim()).expect("reply is JSON");
        assert_eq!(reply.i64_of("id"), Some(self.next));
        Some(reply)
    }

    fn call(&mut self, tool: &str, args: Json) -> (String, Json) {
        let r = self.send("tools/call", Json::obj().set("name", tool).set("arguments", args), false).unwrap();
        assert!(r.get("error").is_none(), "{} failed: {:?}", tool, r);
        let result = r.get("result").unwrap().clone();
        let mut text = String::new();
        for c in result.get("content").and_then(|c| c.as_arr()).unwrap() {
            if c.str_of("type") == Some("text") {
                text.push_str(c.str_of("text").unwrap());
            }
        }
        (text, result)
    }
}

fn cottage() -> String {
    format!("{}/../../demo/cottage.json", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn agent_session_over_stdio() {
    let mut s = Server::start();
    let init = s.send("initialize", Json::obj().set("protocolVersion", "2025-06-18").set("capabilities", Json::obj()).set("clientInfo", Json::obj().set("name", "test").set("version", "0")), false).unwrap();
    let info = init.get("result").and_then(|r| r.get("serverInfo")).unwrap();
    assert_eq!(info.str_of("name"), Some("voxyard"));
    s.send("notifications/initialized", Json::obj(), true);

    let tools = s.send("tools/list", Json::obj(), false).unwrap();
    let names: Vec<String> = tools.get("result").and_then(|r| r.get("tools")).and_then(|t| t.as_arr()).unwrap().iter().map(|t| t.str_of("name").unwrap().to_string()).collect();
    for want in ["new_world", "load_world", "save_world", "observe", "act", "build", "fill", "check", "render", "reference"] {
        assert!(names.iter().any(|n| n == want), "missing tool {}", want);
    }

    let (t, _) = s.call("new_world", Json::obj().set("seed", 19));
    assert!(t.contains("seed 19"), "{}", t);
    let (t, r) = s.call("act", Json::obj().set("actions", "fill -4 51 -9 2 52 -3 rubble keep"));
    assert_eq!(r.get("isError").and_then(|v| v.as_bool()), Some(false), "{}", t);
    let (t, _) = s.call("build", Json::obj().set("blueprint", cottage()).set("at", [-5, 53, -10]));
    assert!(t.contains("cottage"), "{}", t);

    let (t, _) = s.call("check", Json::obj());
    assert!(t.contains("FAIL"), "{}", t);
    assert!(t.contains("door_unreachable") && t.contains("door at (-1,54,-3)"), "{}", t);
    assert!(t.contains("roof_hole") && t.contains("(-1,58,-7), (1,59,-6)"), "{}", t);

    let (t, _) = s.call("check", Json::obj().set("format", "json"));
    let report = Json::parse(&t).expect("check json");
    let issues = report.get("issues").and_then(|i| i.as_arr()).unwrap().clone();
    assert_eq!(issues.len(), 2);
    let (t, r) = s.call("act", Json::obj().set("actions", "goto 6 -4"));
    assert_eq!(r.get("isError").and_then(|v| v.as_bool()), Some(false), "{}", t);
    for i in &issues {
        let fix = i.str_of("fix").unwrap();
        let (t, r) = s.call("act", Json::obj().set("actions", fix));
        assert_eq!(r.get("isError").and_then(|v| v.as_bool()), Some(false), "{}", t);
    }
    let (t, _) = s.call("check", Json::obj());
    assert!(t.starts_with("voxyard check: PASS"), "{}", t);

    let (_, r) = s.call("render", Json::obj().set("width", 320).set("height", 240));
    let img = r.get("content").and_then(|c| c.as_arr()).unwrap().iter().find(|c| c.str_of("type") == Some("image")).expect("render returns an image").clone();
    assert_eq!(img.str_of("mimeType"), Some("image/png"));
    assert!(img.str_of("data").unwrap().starts_with("iVBORw0KGgo"));

    let (t, r) = s.call("act", Json::obj().set("actions", "place nonsense 0 0 0"));
    assert_eq!(r.get("isError").and_then(|v| v.as_bool()), Some(true), "{}", t);

    let unknown = s.send("no/such/method", Json::obj(), false).unwrap();
    assert_eq!(unknown.get("error").and_then(|e| e.i64_of("code")), Some(-32601));

    drop(s.input);
    let status = s.child.wait().unwrap();
    assert!(status.success());
}
