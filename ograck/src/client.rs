/// Client UDP simple
///
/// Il maintient un identifiant unique qui lui est attribué par le serveur lors de la
/// connexion.
///
/// Le client envoie régulièrement des messages de "keep-alive" pour informer le serveur
/// qu'il est toujours actif. Si le serveur ne reçoit pas de message de "keep-alive" d'un
/// client pendant un certain temps, il considère que le client est inactif et le supprime
/// de sa liste.
///
/// Les communications réseau sont gérées dans un thread séparé, ce qui permet au
/// client de rester réactif et de ne pas bloquer l'exécution principale.
///
///     thread principal                  thread (worker)
///    ┌───────────────┐                 ┌───────────────┐
///    │               │-----------------│               │
///    │       tx ---------- commands --------> rx       │
///    │               │-----------------│               │
///    │               │                 │               │
///    │               │-----------------│               │
///    │       rx <---- received_messages ----- tx       │
///    │               │-----------------│               │
///    └───────────────┘                 └───────────────┘
///
use crate::message::{MAX_UDP_DATAGRAM_SIZE, Message, is_valid_player_id};
use crate::server::SERVER_PORT;
use regex::Regex;
use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const CLIENT_TICK: Duration = Duration::from_millis(100);
const CLIENT_ID_TIMEOUT: Duration = Duration::from_secs(5);
const KEEP_ALIVE_INTERVAL: Duration = Duration::from_millis(100);
const SERVER_TIMEOUT: Duration = Duration::from_secs(5);

enum ClientCommand {
    Send(Vec<u8>),
    Shutdown,
}

pub struct Client {
    pub client_id: String,
    commands: Sender<ClientCommand>,
    received_messages: Receiver<Message>,
    worker: Option<JoinHandle<io::Result<()>>>,
}

impl Client {
    /// Le joueur doit fournir son identifiant : le serveur n'en génère plus (D5)
    pub fn connect(server_address: &str, requested_id: &str) -> Result<Self, String> {
        if !is_valid_player_id(requested_id) {
            return Err("Identifiant invalide".to_string());
        }

        let full_address = if server_address.contains(':') {
            server_address.to_string()
        } else {
            format!("{server_address}:{SERVER_PORT}")
        };

        let server_address = full_address
            .parse::<SocketAddr>()
            .map_err(|_| "Adresse IP : format invalide".to_string())?;

        let socket = UdpSocket::bind("0.0.0.0:0")
            .map_err(|error| format!("Échec de liaison du client: {error}"))?;

        socket
            .send_to(
                &Message::NETRegisterID {
                    id: requested_id.to_string(),
                }
                .serialize(),
                server_address,
            )
            .map_err(|error| format!("Échec de requête de l'identifiant client: {error}"))?;

        //1er log verifier la demande envoyee:
        log::debug!(
            "La demande  envoyee a {:?} a l'adresse suivante: {}",
            requested_id,
            server_address
        );

        let deadline = Instant::now() + CLIENT_ID_TIMEOUT;
        let mut buffer = [0u8; MAX_UDP_DATAGRAM_SIZE];

        let client_id = loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err("Expiration de l'attente de l'identifiant client".to_string());
            }

            socket
                .set_read_timeout(Some(remaining))
                .map_err(|error| format!("Échec de configuration du client: {error}"))?;

            match socket.recv_from(&mut buffer) {
                Ok((amount, address)) if address == server_address => {
                    //2eme log attendre la reponse du client:
                    log::debug!(
                        "la reponse recue {:?}, nombre d'octets {:?} et l'adresse de l'expediteur {}",
                        String::from_utf8_lossy(&buffer[..amount]),
                        amount,
                        address
                    );
                    if let Some(Message::NETReturnID { id }) =
                        Message::deserialize(&buffer[..amount])
                    {
                        if requested_id != id {
                            return Err("Mauvais identifiant retourné".to_string());
                        }
                        break id;
                    }
                    if matches!(
                        Message::deserialize(&buffer[..amount]),
                        Some(Message::NETIDTaken)
                    ) {
                        return Err("Identifiant indisponible".to_string());
                    }
                    if matches!(
                        Message::deserialize(&buffer[..amount]),
                        Some(Message::NETServerFull)
                    ) {
                        return Err(
                            "La partie est complète : il ne reste plus de places disponibles."
                                .to_string(),
                        );
                    }
                    if matches!(
                        Message::deserialize(&buffer[..amount]),
                        Some(Message::NETGameAlreadyStarted)
                    ) {
                        return Err("La partie a déjà commencé.".to_string());
                    }
                }
                Ok(_) => {}
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) =>
                {
                    return Err("Identifiant non reçu dans les délais".to_string());
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => {
                    return Err("Échec de réception de l'identifiant".to_string());
                }
            }
        };

        socket
            .set_read_timeout(Some(CLIENT_TICK))
            .map_err(|error| format!("Échec de configuration du client: {}", error))?;

        let (command_tx, command_rx) = mpsc::channel();
        let (received_tx, received_rx) = mpsc::channel();

        let worker_client_id = client_id.clone();

        let worker = thread::spawn(move || {
            run(
                socket,
                server_address,
                worker_client_id,
                command_rx,
                received_tx,
            )
        });

        Ok(Self {
            client_id,
            commands: command_tx,
            received_messages: received_rx,
            worker: Some(worker),
        })
    }

    /// Envoie un message au serveur
    pub fn send(&self, message: &Message) -> io::Result<()> {
        self.commands
            .send(ClientCommand::Send(message.serialize()))
            .map_err(|error| io::Error::new(io::ErrorKind::BrokenPipe, error))?;

        //log la commande est dans le canal
        log::debug!(
            "la commande est place dans le canal {}",
            String::from_utf8_lossy(&message.serialize())
        );
        Ok(())
    }

    /// Récupère un message reçu du serveur.
    ///
    /// Cette méthode est non-bloquante et retourne Ok(None) s'il n'y a pas de message.
    pub fn receive(&self) -> io::Result<Option<Message>> {
        match self.received_messages.try_recv() {
            Ok(message) => {
                //log message recu
                log::debug!(
                    "message recuperer du canal {}",
                    String::from_utf8_lossy(&message.serialize())
                );
                Ok(Some(message))
            }
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "Canal de réception client déconnecté",
            )),
        }
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.commands.send(ClientCommand::Shutdown);

        if let Some(worker) = self.worker.take() {
            match worker.join() {
                Ok(Ok(())) => {}
                Ok(Err(error)) => eprintln!("Arrêt du client avec une erreur: {error}"),
                Err(_) => eprintln!("Panique du fil d'exécution client"),
            }
        }
    }
}

/// Fil d'exécution du côté client de la communication réseau
fn run(
    socket: UdpSocket,
    server_address: SocketAddr,
    client_id: String,
    commands: Receiver<ClientCommand>,
    received_messages: Sender<Message>,
) -> io::Result<()> {
    let mut buffer = [0u8; MAX_UDP_DATAGRAM_SIZE];
    let mut last_keepalive_sent = Instant::now();
    let mut last_received_response = Instant::now();

    loop {
        loop {
            match commands.try_recv() {
                Ok(ClientCommand::Send(bytes)) => {
                    socket.send_to(&bytes, server_address)?;
                }
                Ok(ClientCommand::Shutdown) | Err(TryRecvError::Disconnected) => return Ok(()),
                Err(TryRecvError::Empty) => break,
            }
        }
        if last_keepalive_sent.elapsed() >= KEEP_ALIVE_INTERVAL {
            let keep_alive = Message::NETKeepAlive {
                id: client_id.clone(),
            };

            socket.send_to(&keep_alive.serialize(), server_address)?;
            last_keepalive_sent = Instant::now();
        }

        // Détecter une absence prolongée de réponse du serveur.
        if last_received_response.elapsed() >= SERVER_TIMEOUT {
            if received_messages.send(Message::NETServerShutdown).is_err() {
                eprintln!("Impossible d'envoyer le message au jeu");
            }

            return Ok(());
        }
        match socket.recv_from(&mut buffer) {
            Ok((amount, address)) if address == server_address => {
                log::debug!(
                    "Le worker reçoit un paquet {:?}",
                    String::from_utf8_lossy(&buffer[..amount])
                );

                if let Some(message) = Message::deserialize(&buffer[..amount]) {
                    match message {
                        Message::NETServerAlive => {
                            last_received_response = Instant::now();
                        }

                        Message::NETServerShutdown => {
                            if received_messages.send(Message::NETServerShutdown).is_err() {
                                eprintln!("Impossible d'envoyer le message au jeu");
                            }

                            return Ok(());
                        }

                        other_message => {
                            if received_messages.send(other_message).is_err() {
                                return Ok(());
                            }
                        }
                    }
                }
            }

            Ok(_) => {}

            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::TimedOut
                        | io::ErrorKind::Interrupted
                        | io::ErrorKind::ConnectionReset
                ) => {}

            Err(error) => return Err(error),
        }
    }
}

/// Obtient l'adresse IP locale effective du client
///
/// La façon la plus robuste de le faire est d'établir une connexion UDP vers
/// un serveur externe (comme le DNS de Google) et de lire l'adresse locale
/// utilisée pour cette connexion (l'adresse IP de l'interface réseau utilisée).  
pub fn get_local_ip() -> Option<String> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;

    socket.connect("8.8.8.8:80").ok()?;

    Some(socket.local_addr().ok()?.ip().to_string())
}

/// Vérifie si l'adresse IP saisie respecte le format IPv4 (M1)
pub fn is_valid_ip_address(ip: &str) -> bool {
    let regex = Regex::new(r"^((25[0-5]|2[0-4][0-9]|1[0-9]{2}|[1-9]?[0-9])\.){3}(25[0-5]|2[0-4][0-9]|1[0-9]{2}|[1-9]?[0-9])$").unwrap();
    regex.is_match(ip)
}



#[cfg(test)]
mod tests_taghrid {
    use super::*;

    /// M1 : la regex accepte les adresses IPv4 valides
    #[test]
    fn m1_validation_adresse_ip() {
        assert!(is_valid_ip_address("127.0.0.1"));
        assert!(is_valid_ip_address("192.168.0.12"));
        assert!(is_valid_ip_address("255.255.255.255"));

        assert!(!is_valid_ip_address("300.1.1.1"));
        assert!(!is_valid_ip_address("1.2.3"));
        assert!(!is_valid_ip_address("1..2.3"));
        assert!(!is_valid_ip_address("01.2.3.4"));
        assert!(!is_valid_ip_address("abc.def.ghi.jkl"));
    }
}