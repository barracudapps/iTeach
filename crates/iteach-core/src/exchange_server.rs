//! Serveur à usage unique pour l'échange de points (fonctionnalité `live`).
//!
//! Il sert UN seul point d'accès, `GET /grades/<id de l'offre>`, avec le relevé DÉJÀ chiffré
//! (la clé de déchiffrement n'existe que dans le lien d'offre : le serveur ne la connaît
//! pas). Il exige le jeton d'accès (en-tête `X-Access`), refuse toute adresse hors réseau
//! local, limite les essais erronés, puis s'arrête après le premier téléchargement réussi
//! ou après dix minutes.

use crate::exchange::{is_lan_ip, OFFER_TTL_SECS};
use crate::live_server::{header, local_ips, security_headers, Throttle};
use std::io;
use std::net::IpAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tiny_http::{Method, Response, Server};

pub const OFFER_PORT: u16 = 8747;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfferStatus {
    Waiting,
    /// Le relevé a été téléchargé.
    Delivered,
    Expired,
    Stopped,
}

pub struct OneShotServer {
    port: u16,
    started: Instant,
    ttl: Duration,
    status: Arc<Mutex<OfferStatus>>,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl OneShotServer {
    pub fn start(offer_id: &str, access: &str, ciphertext: Vec<u8>) -> io::Result<OneShotServer> {
        Self::start_with_ttl(
            offer_id,
            access,
            ciphertext,
            Duration::from_secs(OFFER_TTL_SECS as u64),
        )
    }

    pub fn start_with_ttl(
        offer_id: &str,
        access: &str,
        ciphertext: Vec<u8>,
        ttl: Duration,
    ) -> io::Result<OneShotServer> {
        let server = (OFFER_PORT..OFFER_PORT + 10)
            .find_map(|p| Server::http(("0.0.0.0", p)).ok())
            .map(Ok)
            .unwrap_or_else(|| Server::http(("0.0.0.0", 0)))
            .map_err(|e| io::Error::other(e.to_string()))?;
        let port = server
            .server_addr()
            .to_ip()
            .map(|a| a.port())
            .unwrap_or(OFFER_PORT);
        let status = Arc::new(Mutex::new(OfferStatus::Waiting));
        let stop = Arc::new(AtomicBool::new(false));
        let started = Instant::now();
        let (st, sp) = (status.clone(), stop.clone());
        let path = format!("/grades/{offer_id}");
        let access = access.to_string();
        let handle = std::thread::Builder::new()
            .name("iteach-exchange".into())
            .spawn(move || {
                let mut throttle = Throttle::default();
                let set = |s: OfferStatus| *st.lock().unwrap_or_else(|e| e.into_inner()) = s;
                loop {
                    if sp.load(Ordering::Relaxed) {
                        set(OfferStatus::Stopped);
                        break;
                    }
                    if started.elapsed() >= ttl {
                        set(OfferStatus::Expired);
                        break;
                    }
                    let Ok(Some(req)) = server.recv_timeout(Duration::from_millis(200)) else {
                        continue;
                    };
                    let now = started.elapsed().as_millis() as u64;
                    let ip: Option<IpAddr> = req.remote_addr().map(|a| a.ip());
                    // Réseau local uniquement.
                    if !ip.is_some_and(is_lan_ip) {
                        let _ = req.respond(Response::empty(403));
                        continue;
                    }
                    let ip = ip.expect("adresse vérifiée");
                    if throttle.blocked(ip, now) {
                        let _ = req.respond(Response::empty(429));
                        continue;
                    }
                    let given = req
                        .headers()
                        .iter()
                        .find(|h| h.field.equiv("X-Access"))
                        .map(|h| h.value.as_str().to_string())
                        .unwrap_or_default();
                    let ok_path = req.method() == &Method::Get && req.url() == path;
                    if !ok_path {
                        let _ = req.respond(Response::empty(404));
                    } else if !constant_eq(given.as_bytes(), access.as_bytes()) {
                        throttle.fail(ip, now);
                        let _ = req.respond(Response::empty(403));
                    } else {
                        let r = Response::from_data(ciphertext.clone())
                            .with_header(header("Content-Type", "application/octet-stream"));
                        if req.respond(security_headers(r)).is_ok() {
                            set(OfferStatus::Delivered);
                            break;
                        }
                    }
                }
            })?;
        Ok(OneShotServer {
            port,
            started,
            ttl,
            status,
            stop,
            handle: Some(handle),
        })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn status(&self) -> OfferStatus {
        *self.status.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn remaining_secs(&self) -> u64 {
        if self.status() != OfferStatus::Waiting {
            return 0;
        }
        self.ttl.saturating_sub(self.started.elapsed()).as_secs()
    }

    /// Adresses « ip:port » à placer dans le lien d'offre.
    pub fn hosts(&self) -> Vec<String> {
        local_ips()
            .into_iter()
            .filter(|ip| is_lan_ip(*ip))
            .map(|ip| format!("{ip}:{}", self.port))
            .collect()
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for OneShotServer {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Comparaison en temps constant (jeton d'accès).
fn constant_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exchange::*;
    use chrono::NaiveDate;
    use std::io::{Read, Write};
    use std::net::TcpStream;

    fn raw_get(port: u16, path: &str, access: &str) -> u16 {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(
            s,
            "GET {path} HTTP/1.1\r\nHost: x\r\nX-Access: {access}\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        out.split_whitespace().nth(1).unwrap().parse().unwrap()
    }

    fn gb() -> Gradebook {
        let d = crate::demo::demo_data(crate::i18n::Lang::Fr);
        let cid = d.classes[0].id.clone();
        build_gradebook(
            &d,
            &cid,
            None,
            "Mme X",
            None,
            NaiveDate::from_ymd_opt(2026, 1, 1)
                .unwrap()
                .and_hms_opt(0, 0, 0)
                .unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn one_shot_download_then_stops() {
        let gb = gb();
        let (mut offer, ct) = create_offer(&gb, vec![], "Mme X").unwrap();
        let mut srv = OneShotServer::start(&offer.id, &offer.access, ct).unwrap();
        offer.hosts = vec![format!("127.0.0.1:{}", srv.port())];
        assert_eq!(srv.status(), OfferStatus::Waiting);
        assert_eq!(raw_get(srv.port(), "/grades/autre", &offer.access), 404);
        assert_eq!(
            raw_get(srv.port(), &format!("/grades/{}", offer.id), "mauvais"),
            403
        );
        // Mauvaise clé de déchiffrement : le serveur livre quand même, mais le client échoue.
        let mut wrong = offer.clone();
        wrong.key = b64url_key_other();
        assert_eq!(fetch_offer(&wrong), Err("wrong_key".into()));
        // (la livraison ci-dessus a consommé l'offre)
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(srv.status(), OfferStatus::Delivered);
        // Plus aucune livraison : l'erreur exacte dépend du système
        // (connexion refusée ou réinitialisée), mais jamais de relevé.
        let again = fetch_offer(&offer);
        assert!(again.is_err(), "deuxième livraison : {again:?}");
        assert_ne!(again, Err("wrong_key".into()));
        srv.stop();
    }

    fn b64url_key_other() -> String {
        crate::share::b64url_encode(&[7u8; 32])
    }

    #[test]
    fn good_download_roundtrip() {
        let gb = gb();
        let (mut offer, ct) = create_offer(&gb, vec![], "Mme X").unwrap();
        let srv = OneShotServer::start(&offer.id, &offer.access, ct).unwrap();
        offer.hosts = vec![format!("127.0.0.1:{}", srv.port())];
        assert_eq!(fetch_offer(&offer).unwrap().students, gb.students);
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(srv.status(), OfferStatus::Delivered);
    }

    #[test]
    fn throttles_bad_tokens_and_expires() {
        let gb = gb();
        let (offer, ct) = create_offer(&gb, vec![], "X").unwrap();
        let srv = OneShotServer::start_with_ttl(
            &offer.id,
            &offer.access,
            ct,
            Duration::from_millis(1500),
        )
        .unwrap();
        let path = format!("/grades/{}", offer.id);
        for _ in 0..10 {
            assert_eq!(raw_get(srv.port(), &path, "x"), 403);
        }
        assert_eq!(raw_get(srv.port(), &path, &offer.access), 429);
        std::thread::sleep(Duration::from_millis(1900));
        assert_eq!(srv.status(), OfferStatus::Expired);
    }
}
