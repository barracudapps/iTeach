//! Serveur HTTP local des quiz en direct (fonctionnalité `live`).
//!
//! Il tourne sur l'appareil de l'enseignant et n'écoute que le réseau local :
//! aucune donnée ne transite par Internet. Chaque requête doit porter la clé
//! d'accès de la session ; chaque élève reçoit ensuite un jeton personnel.

use crate::i18n::{keys, tr, Lang};
use crate::live::{LiveError, Session, SharedFile};
use std::collections::HashMap;
use std::io::{self, Read};
use std::net::{IpAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tiny_http::{Header, Method, Request, Response, Server};

pub const DEFAULT_PORT: u16 = 8737;
const MAX_BODY: u64 = 8 * 1024;
/// Anti force brute : au-delà de 10 clés erronées par minute, l'adresse est bloquée.
pub(crate) const MAX_BAD_KEYS_PER_MIN: u32 = 10;

/// Compteur d'échecs par adresse IP (fenêtre glissante d'une minute).
#[derive(Default)]
pub(crate) struct Throttle {
    failures: HashMap<IpAddr, (u64, u32)>,
}

impl Throttle {
    pub(crate) fn blocked(&self, ip: IpAddr, now: u64) -> bool {
        self.failures.get(&ip).is_some_and(|(since, n)| {
            now.saturating_sub(*since) < 60_000 && *n >= MAX_BAD_KEYS_PER_MIN
        })
    }
    pub(crate) fn fail(&mut self, ip: IpAddr, now: u64) {
        let e = self.failures.entry(ip).or_insert((now, 0));
        if now.saturating_sub(e.0) >= 60_000 {
            *e = (now, 0);
        }
        e.1 += 1;
        if self.failures.len() > 10_000 {
            self.failures
                .retain(|_, (since, _)| now.saturating_sub(*since) < 60_000);
        }
    }
}
const PAGE: &str = include_str!("../assets/live_student.html");

pub struct LiveServer {
    session: Arc<Mutex<Session>>,
    port: u16,
    started: Instant,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl LiveServer {
    /// Démarre le serveur (port 8737 à 8746, sinon un port libre).
    pub fn start(session: Session) -> io::Result<LiveServer> {
        let server = (DEFAULT_PORT..DEFAULT_PORT + 10)
            .find_map(|p| Server::http(("0.0.0.0", p)).ok())
            .map(Ok)
            .unwrap_or_else(|| Server::http(("0.0.0.0", 0)))
            .map_err(|e| io::Error::other(e.to_string()))?;
        let port = server
            .server_addr()
            .to_ip()
            .map(|a| a.port())
            .unwrap_or(DEFAULT_PORT);
        let session = Arc::new(Mutex::new(session));
        let stop = Arc::new(AtomicBool::new(false));
        let started = Instant::now();
        let (s, st) = (session.clone(), stop.clone());
        let handle = std::thread::Builder::new()
            .name("iteach-live".into())
            .spawn(move || {
                let i18n = student_strings();
                let mut throttle = Throttle::default();
                while !st.load(Ordering::Relaxed) {
                    match server.recv_timeout(Duration::from_millis(200)) {
                        Ok(Some(req)) => {
                            let now = started.elapsed().as_millis() as u64;
                            let ip = req.remote_addr().map(|a| a.ip());
                            if ip.is_some_and(|ip| throttle.blocked(ip, now)) {
                                let _ = json(
                                    req,
                                    429,
                                    serde_json::json!({ "error": "too_many_attempts" }),
                                );
                                continue;
                            }
                            if let Ok(403) = handle(req, &s, now, &i18n) {
                                if let Some(ip) = ip {
                                    throttle.fail(ip, now);
                                }
                            }
                        }
                        Ok(None) => {}
                        Err(_) => std::thread::sleep(Duration::from_millis(50)),
                    }
                }
            })?;
        Ok(LiveServer {
            session,
            port,
            started,
            stop,
            handle: Some(handle),
        })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn now_ms(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }

    /// Accès verrouillé à la session (commandes de l'enseignant).
    pub fn session(&self) -> MutexGuard<'_, Session> {
        self.session.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Adresse à encoder dans le QR code.
    pub fn url(&self, ip: IpAddr) -> String {
        let key = self.session().key.clone();
        format!("http://{ip}:{}/?k={key}", self.port)
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for LiveServer {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Adresses IPv4 locales candidates (Wi-Fi, Ethernet, point d'accès).
/// Technique sans envoi de paquet : `connect` UDP sélectionne l'interface de sortie.
pub fn local_ips() -> Vec<IpAddr> {
    let mut out: Vec<IpAddr> = vec![];
    for target in [
        "8.8.8.8:80",
        "192.168.255.255:9",
        "10.255.255.255:9",
        "172.31.255.255:9",
    ] {
        if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
            if sock.connect(target).is_ok() {
                if let Ok(addr) = sock.local_addr() {
                    let ip = addr.ip();
                    if !ip.is_loopback() && !ip.is_unspecified() && !out.contains(&ip) {
                        out.push(ip);
                    }
                }
            }
        }
    }
    out
}

/// Textes de la page élève, dans les 4 langues (l'élève choisit la sienne).
fn student_strings() -> String {
    let mut all = serde_json::Map::new();
    for lang in Lang::ALL {
        let mut m = serde_json::Map::new();
        for k in keys(lang).into_iter().filter(|k| {
            k.starts_with("live_student.")
                || k.starts_with("gen.true")
                || k.starts_with("gen.false")
        }) {
            let short = k.trim_start_matches("live_student.");
            m.insert(short.to_string(), serde_json::Value::String(tr(lang, k)));
        }
        all.insert(lang.code().to_string(), serde_json::Value::Object(m));
    }
    serde_json::Value::Object(all).to_string()
}

pub(crate) fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("en-tête valide")
}

pub(crate) fn security_headers<R: Read>(r: Response<R>) -> Response<R> {
    r.with_header(header("Cache-Control", "no-store"))
        .with_header(header("X-Content-Type-Options", "nosniff"))
        .with_header(header("Referrer-Policy", "no-referrer"))
}

fn json(req: Request, status: u16, body: serde_json::Value) -> io::Result<u16> {
    let r = Response::from_string(body.to_string())
        .with_status_code(status)
        .with_header(header("Content-Type", "application/json; charset=utf-8"));
    req.respond(security_headers(r)).map(|_| status)
}

fn error(req: Request, e: LiveError) -> io::Result<u16> {
    let status = match e {
        LiveError::BadKey | LiveError::BadToken => 403,
        LiveError::Locked | LiveError::Full | LiveError::NameTaken | LiveError::AlreadyAnswered => {
            409
        }
        _ => 400,
    };
    json(req, status, serde_json::json!({ "error": e.code() }))
}

fn percent_decode(s: &str) -> String {
    let bytes = s.replace('+', " ").into_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(&String::from_utf8_lossy(&bytes[i + 1..i + 3]), 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn split_url(url: &str) -> (String, HashMap<String, String>) {
    let (path, query) = url.split_once('?').unwrap_or((url, ""));
    let params = query
        .split('&')
        .filter_map(|kv| {
            kv.split_once('=')
                .map(|(k, v)| (percent_decode(k), percent_decode(v)))
        })
        .collect();
    (path.to_string(), params)
}

fn read_body(req: &mut Request) -> serde_json::Value {
    let mut buf = String::new();
    let _ = req.as_reader().take(MAX_BODY).read_to_string(&mut buf);
    serde_json::from_str(&buf).unwrap_or(serde_json::Value::Null)
}

/// Traite une requête ; renvoie le code HTTP (403 = clé ou jeton refusé).
fn handle(
    mut req: Request,
    session: &Arc<Mutex<Session>>,
    now: u64,
    i18n: &str,
) -> io::Result<u16> {
    let (path, q) = split_url(req.url());
    let method = req.method().clone();
    let lock = || session.lock().unwrap_or_else(|e| e.into_inner());

    match (method, path.as_str()) {
        (Method::Get, "/") => {
            let lang = lock().settings.lang.code();
            let html = PAGE.replace("/*I18N*/{}", i18n).replace("__LANG__", lang);
            let r = Response::from_string(html)
                .with_header(header("Content-Type", "text/html; charset=utf-8"))
                .with_header(header("Content-Security-Policy", "default-src 'self'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src 'self' data:"));
            req.respond(security_headers(r)).map(|_| 200)
        }
        (Method::Get, "/api/lobby") => {
            let s = lock();
            match s.check_key(q.get("k").map(String::as_str).unwrap_or("")) {
                Ok(()) => {
                    let v = s.lobby_view();
                    drop(s);
                    json(req, 200, v)
                }
                Err(e) => {
                    drop(s);
                    error(req, e)
                }
            }
        }
        (Method::Post, "/api/join") => {
            let body = read_body(&mut req);
            let result = lock().join(
                body["k"].as_str().unwrap_or(""),
                body["name"].as_str().unwrap_or(""),
            );
            match result {
                Ok((id, token)) => json(req, 200, serde_json::json!({ "id": id, "token": token })),
                Err(e) => error(req, e),
            }
        }
        (Method::Get, "/api/state") => {
            let s = lock();
            let result = s
                .check_key(q.get("k").map(String::as_str).unwrap_or(""))
                .and_then(|_| s.student_view(q.get("t").map(String::as_str).unwrap_or(""), now));
            drop(s);
            match result {
                Ok(v) => json(req, 200, v),
                Err(e) => error(req, e),
            }
        }
        (Method::Post, "/api/answer") => {
            let body = read_body(&mut req);
            let mut s = lock();
            let result = s.check_key(body["k"].as_str().unwrap_or("")).and_then(|_| {
                let index = body["index"].as_u64().unwrap_or(u64::MAX) as usize;
                s.answer(
                    body["t"].as_str().unwrap_or(""),
                    index,
                    body["value"].as_str().unwrap_or(""),
                    now,
                )
            });
            drop(s);
            match result {
                Ok(correct) => json(
                    req,
                    200,
                    serde_json::json!({ "ok": true, "correct": correct }),
                ),
                Err(e) => error(req, e),
            }
        }
        (Method::Post, "/api/feedback") => {
            let body = read_body(&mut req);
            let mut s = lock();
            let result = s.check_key(body["k"].as_str().unwrap_or("")).and_then(|_| {
                s.send_feedback(
                    body["t"].as_str().unwrap_or(""),
                    body["text"].as_str().unwrap_or(""),
                    body["anonymous"].as_bool().unwrap_or(true),
                    now,
                )
            });
            drop(s);
            match result {
                Ok(()) => json(req, 200, serde_json::json!({ "ok": true })),
                Err(e) => error(req, e),
            }
        }
        (Method::Get, p) if p.starts_with("/files/") => {
            let id: usize = p.trim_start_matches("/files/").parse().unwrap_or(0);
            let s = lock();
            let allowed = s
                .check_key(q.get("k").map(String::as_str).unwrap_or(""))
                .is_ok()
                && s.participant(q.get("t").map(String::as_str).unwrap_or(""))
                    .is_some();
            let file: Option<SharedFile> = s.files.iter().find(|f| f.id == id).cloned();
            drop(s);
            match (allowed, file) {
                (false, _) => error(req, LiveError::BadToken),
                (true, None) => req
                    .respond(Response::from_string("not found").with_status_code(404))
                    .map(|_| 404),
                (true, Some(f)) => match std::fs::File::open(&f.path) {
                    Ok(file) => {
                        let safe: String = f
                            .name
                            .chars()
                            .map(|c| if c == '"' || c.is_control() { '_' } else { c })
                            .collect();
                        let r = Response::from_file(file)
                            .with_header(header("Content-Type", "application/octet-stream"))
                            .with_header(header(
                                "Content-Disposition",
                                &format!(
                                    "attachment; filename=\"{}\"",
                                    safe.replace(|c: char| !c.is_ascii(), "_")
                                ),
                            ));
                        req.respond(security_headers(r)).map(|_| 200)
                    }
                    Err(_) => req
                        .respond(Response::from_string("not found").with_status_code(404))
                        .map(|_| 404),
                },
            }
        }
        _ => req
            .respond(Response::from_string("not found").with_status_code(404))
            .map(|_| 404),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live::{Identity, LiveKind, LiveQuestion, Pace, Settings};
    use std::io::Write;
    use std::net::TcpStream;

    /// Requête HTTP minimale (évite une dépendance de test).
    fn http(port: u16, method: &str, path: &str, body: &str) -> (u16, String) {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(s, "{method} {path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        let status = out.split_whitespace().nth(1).unwrap().parse().unwrap();
        let body = out
            .split_once("\r\n\r\n")
            .map(|x| x.1.to_string())
            .unwrap_or_default();
        (status, body)
    }

    #[test]
    fn end_to_end_over_http() {
        let settings = Settings {
            title: "Interro".into(),
            pace: Pace::TeacherLed,
            identity: Identity::FreeName,
            show_leaderboard: false,
            lang: Lang::Nl,
            roster: vec![],
            extended_time: vec![],
            adaptations: vec![],
        };
        let q = vec![LiveQuestion {
            prompt: "3×4".into(),
            kind: LiveKind::Numeric,
            choices: vec![],
            answer: "12".into(),
            points: 1.0,
            time_limit: None,
        }];
        let mut srv = LiveServer::start(Session::new(settings, q, 3)).unwrap();
        let port = srv.port();
        let key = srv.session().key.clone();

        let (st, page) = http(port, "GET", &format!("/?k={key}"), "");
        assert_eq!(st, 200);
        assert!(page.contains("\"nl\"") && !page.contains("/*I18N*/"));

        assert_eq!(http(port, "GET", "/api/lobby?k=NOPE00", "").0, 403);
        let (st, body) = http(
            port,
            "POST",
            "/api/join",
            &format!(r#"{{"k":"{key}","name":"Noah"}}"#),
        );
        assert_eq!(st, 200, "{body}");
        let token = serde_json::from_str::<serde_json::Value>(&body).unwrap()["token"]
            .as_str()
            .unwrap()
            .to_string();

        {
            let now = srv.now_ms();
            srv.session().start(now);
        }
        let (st, body) = http(port, "GET", &format!("/api/state?k={key}&t={token}"), "");
        assert_eq!(st, 200);
        assert!(
            !body.contains("\"12\""),
            "la réponse ne doit pas fuiter : {body}"
        );
        let (st, body) = http(
            port,
            "POST",
            "/api/answer",
            &format!(r#"{{"k":"{key}","t":"{token}","index":0,"value":"12"}}"#),
        );
        assert_eq!(st, 200, "{body}");
        assert!(body.contains("\"correct\":true"));
        assert_eq!(
            http(
                port,
                "POST",
                "/api/answer",
                &format!(r#"{{"k":"{key}","t":"{token}","index":0,"value":"12"}}"#)
            )
            .0,
            409
        );
        assert_eq!(http(port, "GET", "/files/1?k=x&t=y", "").0, 403);
        // Force brute : après 10 échecs en une minute, l'adresse est bloquée (429).
        for _ in 0..10 {
            http(port, "GET", "/api/lobby?k=ZZZZZZ", "");
        }
        assert_eq!(http(port, "GET", &format!("/api/lobby?k={key}"), "").0, 429);
        srv.stop();
    }

    #[test]
    fn url_decoding() {
        let (p, q) = split_url("/api/state?k=AB%2BC&t=x+y");
        assert_eq!(p, "/api/state");
        assert_eq!(q["k"], "AB+C");
        assert_eq!(q["t"], "x y");
    }
}
