//! Tor pour la session privée : client `arti` (Tor Project, en Rust) intégré au processus,
//! exposé à Chromium par un petit proxy SOCKS5 sur 127.0.0.1.
//!
//! Chromium envoie les noms d'hôte au proxy SOCKS5 : la résolution DNS se fait donc dans Tor.
//! Le port est réservé dès `start()` ; les connexions attendent la fin de l'amorçage.

use arti_client::{
    DangerouslyIntoTorAddr, IntoTorAddr, StreamPrefs, TorAddr, TorClient, TorClientConfig,
    config::TorClientConfigBuilder,
};
use cef::*;
use serde_json::{Value as Json, json};
use std::{
    net::{IpAddr, SocketAddr},
    sync::{Arc, Mutex, OnceLock, RwLock},
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::watch,
};
use tor_rtcompat::PreferredRuntime;

type Client = Arc<TorClient<PreferredRuntime>>;

#[derive(Clone, Debug, PartialEq)]
enum Status {
    Off,
    Connecting(u8),
    Ready,
    Error(String),
}

struct Tor {
    runtime: tokio::runtime::Runtime,
    port: u16,
    status: Mutex<Status>,
    client: RwLock<Option<Client>>,
    ready: watch::Sender<bool>,
}

static TOR: OnceLock<Tor> = OnceLock::new();

wrap_task! {
    struct StatusChanged;

    impl Task {
        fn execute(&self) {
            crate::ui::on_network_status();
        }
    }
}

fn set_status(status: Status) {
    if let Some(tor) = TOR.get() {
        let mut current = tor.status.lock().unwrap_or_else(|e| e.into_inner());
        if *current == status {
            return;
        }
        *current = status;
    }
    let mut task = StatusChanged::new();
    post_task(ThreadId::UI, Some(&mut task));
}

/// Démarre Tor (une seule fois). Sans effet si déjà lancé.
pub fn start() {
    if TOR.get().is_some() {
        return;
    }
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("tor")
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(err) => {
            eprintln!("[nimaigai] Tor : runtime impossible : {err}");
            return;
        }
    };
    // Port choisi par le système, réservé tout de suite.
    let std_listener = match std::net::TcpListener::bind("127.0.0.1:0") {
        Ok(l) => l,
        Err(err) => {
            eprintln!("[nimaigai] Tor : port SOCKS indisponible : {err}");
            return;
        }
    };
    let port = std_listener.local_addr().map(|a| a.port()).unwrap_or(0);
    let _ = std_listener.set_nonblocking(true);
    let (ready_tx, ready_rx) = watch::channel(false);
    let tor = Tor {
        runtime,
        port,
        status: Mutex::new(Status::Connecting(0)),
        client: RwLock::new(None),
        ready: ready_tx,
    };
    if TOR.set(tor).is_err() {
        return;
    }
    let tor = TOR.get().expect("Tor initialisé");
    tor.runtime.spawn(async move {
        match TcpListener::from_std(std_listener) {
            Ok(listener) => serve(listener, ready_rx).await,
            Err(err) => set_status(Status::Error(format!("proxy : {err}"))),
        }
    });
    tor.runtime.spawn(bootstrap());
    set_status(Status::Connecting(0));
}

async fn bootstrap() {
    let dir = crate::state::data_dir().join("tor");
    let config: TorClientConfig =
        match TorClientConfigBuilder::from_directories(dir.join("etat"), dir.join("cache")).build()
        {
            Ok(c) => c,
            Err(err) => {
                set_status(Status::Error(format!("configuration : {err}")));
                return;
            }
        };
    let client = match TorClient::builder().config(config).create_unbootstrapped() {
        Ok(c) => c,
        Err(err) => {
            set_status(Status::Error(format!("{err}")));
            return;
        }
    };
    // Progression de l'amorçage, affichée dans la barre de commande.
    let watcher = client.clone();
    let progress = tokio::spawn(async move {
        loop {
            let frac = watcher.bootstrap_status().as_frac();
            set_status(Status::Connecting(
                (frac * 100.0).round().clamp(0.0, 99.0) as u8
            ));
            tokio::time::sleep(Duration::from_millis(400)).await;
        }
    });
    let result = client.bootstrap().await;
    progress.abort();
    match result {
        Ok(()) => {
            if let Some(tor) = TOR.get() {
                *tor.client.write().unwrap_or_else(|e| e.into_inner()) = Some(client);
                let _ = tor.ready.send(true);
            }
            set_status(Status::Ready);
        }
        Err(err) => set_status(Status::Error(format!("{err}"))),
    }
}

/// Port du proxy SOCKS5, si Tor a été démarré.
pub fn socks_port() -> Option<u16> {
    TOR.get().map(|t| t.port).filter(|p| *p != 0)
}

/// Nouvelle identité : les prochaines connexions utilisent de nouveaux circuits.
pub fn new_identity() {
    if let Some(tor) = TOR.get() {
        let mut guard = tor.client.write().unwrap_or_else(|e| e.into_inner());
        if let Some(client) = guard.as_ref() {
            *guard = Some(client.isolated_client());
        }
    }
}

pub fn shutdown() {
    // Le runtime s'arrête avec le processus ; rien n'est écrit hors du dossier `tor/`.
}

pub fn status_json() -> Json {
    let status = TOR
        .get()
        .map(|t| t.status.lock().unwrap_or_else(|e| e.into_inner()).clone())
        .unwrap_or(Status::Off);
    match status {
        Status::Off => json!({ "status": "off" }),
        Status::Connecting(p) => json!({ "status": "connecting", "progress": p }),
        Status::Ready => json!({ "status": "ready" }),
        Status::Error(e) => json!({ "status": "error", "detail": e }),
    }
}

// — Proxy SOCKS5 minimal (RFC 1928, sans authentification, commande CONNECT uniquement) —

async fn serve(listener: TcpListener, ready: watch::Receiver<bool>) {
    loop {
        let Ok((stream, peer)) = listener.accept().await else {
            continue;
        };
        // N'accepte que des connexions locales.
        if !peer.ip().is_loopback() {
            continue;
        }
        let ready = ready.clone();
        tokio::spawn(async move {
            let _ = handle(stream, ready).await;
        });
    }
}

const REP_OK: u8 = 0x00;
const REP_FAILURE: u8 = 0x01;
const REP_HOST_UNREACHABLE: u8 = 0x04;
const REP_COMMAND_NOT_SUPPORTED: u8 = 0x07;
const REP_ADDRESS_NOT_SUPPORTED: u8 = 0x08;

async fn reply(stream: &mut TcpStream, code: u8) -> std::io::Result<()> {
    stream.write_all(&[5, code, 0, 1, 0, 0, 0, 0, 0, 0]).await
}

#[derive(Debug, PartialEq)]
enum Target {
    Host(String, u16),
    Ip(IpAddr, u16),
}

/// Lit la négociation et la requête SOCKS5. Renvoie la cible, ou le code d'erreur à envoyer.
async fn read_request<S: AsyncReadExt + AsyncWriteExt + Unpin>(
    stream: &mut S,
) -> std::io::Result<Result<Target, u8>> {
    let mut head = [0u8; 2];
    stream.read_exact(&mut head).await?;
    if head[0] != 5 {
        return Err(std::io::Error::other("pas du SOCKS5"));
    }
    let mut methods = vec![0u8; head[1] as usize];
    stream.read_exact(&mut methods).await?;
    if !methods.contains(&0) {
        stream.write_all(&[5, 0xFF]).await?;
        return Err(std::io::Error::other("authentification non gérée"));
    }
    stream.write_all(&[5, 0]).await?;

    let mut req = [0u8; 4];
    stream.read_exact(&mut req).await?;
    if req[0] != 5 {
        return Err(std::io::Error::other("version"));
    }
    let target = match req[3] {
        1 => {
            let mut b = [0u8; 4];
            stream.read_exact(&mut b).await?;
            let port = stream.read_u16().await?;
            Ok(Target::Ip(IpAddr::from(b), port))
        }
        3 => {
            let len = stream.read_u8().await? as usize;
            let mut name = vec![0u8; len];
            stream.read_exact(&mut name).await?;
            let port = stream.read_u16().await?;
            match String::from_utf8(name) {
                Ok(host) => Ok(Target::Host(host, port)),
                Err(_) => Err(REP_ADDRESS_NOT_SUPPORTED),
            }
        }
        4 => {
            let mut b = [0u8; 16];
            stream.read_exact(&mut b).await?;
            let port = stream.read_u16().await?;
            Ok(Target::Ip(IpAddr::from(b), port))
        }
        _ => Err(REP_ADDRESS_NOT_SUPPORTED),
    };
    if req[1] != 1 {
        return Ok(Err(REP_COMMAND_NOT_SUPPORTED));
    }
    Ok(target)
}

async fn handle(mut stream: TcpStream, mut ready: watch::Receiver<bool>) -> std::io::Result<()> {
    let target = match read_request(&mut stream).await? {
        Ok(t) => t,
        Err(code) => return reply(&mut stream, code).await,
    };
    // Attend l'amorçage de Tor (2 minutes au plus).
    if tokio::time::timeout(Duration::from_secs(120), ready.wait_for(|r| *r))
        .await
        .is_err()
    {
        return reply(&mut stream, REP_FAILURE).await;
    }
    let client = TOR
        .get()
        .and_then(|t| t.client.read().ok().and_then(|g| g.clone()));
    let Some(client) = client else {
        return reply(&mut stream, REP_FAILURE).await;
    };
    let addr: Result<TorAddr, _> = match &target {
        Target::Host(host, port) => (host.as_str(), *port).into_tor_addr(),
        Target::Ip(ip, port) => SocketAddr::new(*ip, *port).into_tor_addr_dangerously(),
    };
    let Ok(addr) = addr else {
        return reply(&mut stream, REP_ADDRESS_NOT_SUPPORTED).await;
    };
    let mut prefs = StreamPrefs::new();
    prefs.connect_to_onion_services(arti_client::config::BoolOrAuto::Explicit(true));
    let mut tor_stream = match client.connect_with_prefs(addr, &prefs).await {
        Ok(s) => s,
        Err(_) => return reply(&mut stream, REP_HOST_UNREACHABLE).await,
    };
    reply(&mut stream, REP_OK).await?;
    tokio::io::copy_bidirectional(&mut stream, &mut tor_stream).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn requete_socks5_par_nom() {
        let (mut client, mut server) = tokio::io::duplex(256);
        let task = tokio::spawn(async move { read_request(&mut server).await.unwrap() });
        // Négociation : version 5, 1 méthode (aucune auth)
        client.write_all(&[5, 1, 0]).await.unwrap();
        let mut answer = [0u8; 2];
        client.read_exact(&mut answer).await.unwrap();
        assert_eq!(answer, [5, 0]);
        // CONNECT example.onion:443
        let host = b"example.onion";
        let mut req = vec![5, 1, 0, 3, host.len() as u8];
        req.extend_from_slice(host);
        req.extend_from_slice(&443u16.to_be_bytes());
        client.write_all(&req).await.unwrap();
        assert_eq!(
            task.await.unwrap(),
            Ok(Target::Host("example.onion".into(), 443))
        );
    }

    #[tokio::test]
    async fn commande_bind_refusee() {
        let (mut client, mut server) = tokio::io::duplex(256);
        let task = tokio::spawn(async move { read_request(&mut server).await.unwrap() });
        client.write_all(&[5, 1, 0]).await.unwrap();
        let mut answer = [0u8; 2];
        client.read_exact(&mut answer).await.unwrap();
        client
            .write_all(&[5, 2, 0, 1, 127, 0, 0, 1, 0, 80])
            .await
            .unwrap();
        assert_eq!(task.await.unwrap(), Err(REP_COMMAND_NOT_SUPPORTED));
    }
}
