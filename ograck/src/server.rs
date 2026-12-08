///
/// Serveur UDP simple
///
/// Le serveur maintient une liste des clients connectés et l'horodatage de la
/// dernière communication de chacun. Il peut ainsi supprimer les clients inactifs en
/// fonction d'un délai d'expiration.
///
/// Le serveur peut envoyer des messages à tous les clients ou à un client spécifique.
/// L'interface exposée au réseau repose sur des messages sérialisés définis dans le
/// module "message". L'interface exposée aux utilisateurs du serveur est encapsulée
/// dans la structure "Server" et utilise l'énumération Message comme protocole de
/// communication.
///
/// Les communications réseau sont gérées dans un thread séparé, ce qui permet au
/// serveur de rester réactif et de ne pas bloquer l'exécution principale.
///
///     thread principal                  thread (worker)
///    ┌───────────────┐                 ┌───────────────┐
///    │               |-----------------│               │
///    │       tx ---------- commands --------> rx       │
///    │               │-----------------│               │
///    │               │                 │               │
///    │               │-----------------│               │
///    │       rx <---- received_messages ----- tx       │
///    │               │-----------------│               │
///    └───────────────┘                 └───────────────┘
///
use std::collections::{HashMap, HashSet};
use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::message::{MAX_UDP_DATAGRAM_SIZE, Message, is_valid_player_id, player_ids_equivalent};

pub const SERVER_PORT: u16 = 50505;
pub const KEEPALIVE_TIMEOUT: Duration = Duration::from_millis(500);

const SERVER_TICK: Duration = Duration::from_millis(100);
const CLIENT_ID_COUNT: usize = 1_000;
const MAX_PLAYERS: usize = 8; // M12 : nombre maximal de joueurs dans une partie

enum ServerCommand {
    SendToAllExcept(String, Vec<u8>),
    SendToOne(String, Vec<u8>),
    // Some(joueurs admis)au lancement de la partie, None à la fin (C11)
    SetGameStarted(Option<HashSet<String>>),
    Shutdown,
}

struct ClientInfo {
    address: SocketAddr,
    last_seen: Instant,
}

pub struct Server {
    commands: Sender<ServerCommand>,
    received_messages: Mutex<Receiver<Message>>,
    worker: Option<JoinHandle<io::Result<()>>>,
}

impl Server {
    /// Démarre le serveur
    pub fn start() -> io::Result<Self> {
        let socket = UdpSocket::bind(format!("0.0.0.0:{SERVER_PORT}"))?;
        socket.set_read_timeout(Some(SERVER_TICK))?;

        let (command_tx, command_rx) = mpsc::channel();
        let (received_tx, received_rx) = mpsc::channel();
        let worker = thread::spawn(move || run(socket, command_rx, received_tx));

        Ok(Self {
            commands: command_tx,
            received_messages: Mutex::new(received_rx),
            worker: Some(worker),
        })
    }

    /// Envoie un message à tous les clients sauf un
    pub fn send_to_all_except(
        &self,
        excluded_client_id: &str,
        message: &Message,
    ) -> io::Result<()> {
        self.commands
            .send(ServerCommand::SendToAllExcept(
                excluded_client_id.to_owned(),
                message.serialize(),
            ))
            .map_err(|error| io::Error::new(io::ErrorKind::BrokenPipe, error))
    }

    /// Envoie un message à un client
    pub fn send_to_one(&self, client_id: &str, message: &Message) -> io::Result<()> {
        self.commands
            .send(ServerCommand::SendToOne(
                client_id.to_owned(),
                message.serialize(),
            ))
            .map_err(|error| io::Error::new(io::ErrorKind::BrokenPipe, error))
    }

    // Indique au serveur que la partie commence ou se termine (C11)

    pub fn set_game_started(&self, admitted_players: Option<HashSet<String>>) -> io::Result<()> {
        self.commands
            .send(ServerCommand::SetGameStarted(admitted_players))
            .map_err(|error| io::Error::new(io::ErrorKind::BrokenPipe, error))
    }

    /// Récupère un message reçu d'un client
    /// Cette méthode est non-bloquante et retourne Ok(None) s'il n'y a pas de message.
    pub fn receive(&self) -> io::Result<Option<Message>> {
        let received_messages = self
            .received_messages
            .lock()
            .map_err(|_| io::Error::other("Server receive lock is poisoned"))?;

        match received_messages.try_recv() {
            Ok(message) => Ok(Some(message)),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "Server receive channel is disconnected",
            )),
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.commands.send(ServerCommand::Shutdown);

        if let Some(worker) = self.worker.take() {
            match worker.join() {
                Ok(Ok(())) => {}
                Ok(Err(error)) => eprintln!("Arrêt du serveur, erreur: {error}"),
                Err(_) => eprintln!("Panique du fil d'exécution serveur"),
            }
        }
    }
}

/// Fil d'exécution du côté serveur de la communication réseau
fn run(
    socket: UdpSocket,
    commands: Receiver<ServerCommand>,
    received_messages: Sender<Message>,
) -> io::Result<()> {
    let mut clients: HashMap<String, ClientInfo> = HashMap::new();
    let mut buffer = [0u8; MAX_UDP_DATAGRAM_SIZE];

    // Permet de verifier si la partie est commencee et qui etait present au lencement (C11)
    let mut game_started = false;
    let mut admitted_players: HashSet<String> = HashSet::new();

    loop {
        loop {
            match commands.try_recv() {
                Ok(ServerCommand::SendToAllExcept(excluded_client_id, bytes)) => {
                    prune_expired_clients(&mut clients, &received_messages)?;
                    for (client_id, client) in &clients {
                        if client_id == &excluded_client_id {
                            continue;
                        }
                        //log envoi a chaqun sauf le client
                        log::debug!(
                            "destinataire {:?}, son adresse {} et contenue de message {}",
                            client_id,
                            client.address,
                            String::from_utf8_lossy(&bytes)
                        );
                        if let Err(error) = socket.send_to(&bytes, client.address) {
                            eprintln!(
                                "Échec de communication avec le client {}: {error}",
                                client.address
                            );
                        }
                    }
                }
                Ok(ServerCommand::SendToOne(client_id, bytes)) => {
                    prune_expired_clients(&mut clients, &received_messages)?;

                    //log envoi a un seul client
                    log::debug!(
                        "destinataire {:?} et contenue de message {}",
                        client_id,
                        String::from_utf8_lossy(&bytes)
                    );
                    if let Some(client) = clients.get(&client_id)
                        && let Err(error) = socket.send_to(&bytes, client.address)
                    {
                        eprintln!(
                            "Échec de communication avec le client {}: {error}",
                            client.address
                        );
                    }
                }
                Ok(ServerCommand::SetGameStarted(players)) => {
                    game_started = players.is_some();
                    admitted_players = players.unwrap_or_default();
                }
                Ok(ServerCommand::Shutdown) | Err(TryRecvError::Disconnected) => {
                    let shutdown_message = Message::NETServerShutdown.serialize();
                    for client in clients.values() {
                        if let Err(error) = socket.send_to(&shutdown_message, client.address) {
                            eprintln!(
                                "Échec de communication avec le client {}: {error}",
                                client.address
                            );
                        }
                    }
                    return Ok(());
                }
                Err(TryRecvError::Empty) => break,
            }
        }

        match socket.recv_from(&mut buffer) {
            Ok((amount, address)) => {
                //log recuperer les paquets
                log::debug!(
                    "la reponse recue {:?}, nombre d'octets {:?} et l'adresse de l'expediteur {}",
                    String::from_utf8_lossy(&buffer[..amount]),
                    amount,
                    address
                );
                if let Some(message) = Message::deserialize(&buffer[..amount]) {
                    match message {
                        Message::NETKeepAlive { id } => {
                            //log si le client est toujours actif
                            log::debug!("Le serveur recoit le keep-alive de {}", id);
                            // apres le lancement, un inconnu est ignore
                            if can_join_game(game_started, admitted_players.contains(&id)) {
                                clients.insert(
                                    id,
                                    ClientInfo {
                                        address,
                                        last_seen: Instant::now(),
                                    },
                                );
                            }
                            if let Err(error) =
                                socket.send_to(&Message::NETServerAlive.serialize(), address)
                            {
                                eprintln!(
                                    "Échec de l'envoi du signal de vide a ladresse : {address} avec l'erreur: {error}",
                                );
                            }
                        }
                        Message::NETGetID => {
                            //m12
                            if is_full(&clients) {
                                socket.send_to(&Message::NETServerFull.serialize(), address)?;
                            } else if !can_join_game(game_started, false) {
                                // un identifiant genere est toujours nouveau
                                socket.send_to(
                                    &Message::NETGameAlreadyStarted.serialize(),
                                    address,
                                )?;
                            } else if let Some(id) = generate_client_id(&clients) {
                                clients.insert(
                                    id.clone(),
                                    ClientInfo {
                                        address,
                                        last_seen: Instant::now(),
                                    },
                                );

                                let response = Message::NETReturnID { id };
                                socket.send_to(&response.serialize(), address)?;
                            } else {
                                eprintln!("Identifiant client indisponible");
                            }
                        }
                        Message::NETRegisterID { id } => {
                            prune_expired_clients(&mut clients, &received_messages)?;

                            //m12
                            if is_full(&clients) {
                                socket.send_to(&Message::NETServerFull.serialize(), address)?;
                            } else if !can_join_game(game_started, admitted_players.contains(&id)) {
                                // partie commencée et joueur inconnu
                                socket.send_to(
                                    &Message::NETGameAlreadyStarted.serialize(),
                                    address,
                                )?;
                            } else if can_register_client_id(&clients, &id) {
                                clients.insert(
                                    id.clone(),
                                    ClientInfo {
                                        address,
                                        last_seen: Instant::now(),
                                    },
                                );

                                socket
                                    .send_to(&Message::NETReturnID { id }.serialize(), address)?;
                            } else {
                                socket.send_to(&Message::NETIDTaken.serialize(), address)?;
                            }
                        }
                        Message::C2SObstacles { ref id }
                            if clients
                                .get(id)
                                .is_some_and(|client| client.address == address) =>
                        {
                            received_messages.send(message).map_err(|error| {
                                io::Error::new(io::ErrorKind::BrokenPipe, error)
                            })?;
                        }
                        Message::C2SPosition { ref id, .. }
                            if clients
                                .get(id)
                                .is_some_and(|client| client.address == address) =>
                        {
                            received_messages.send(message).map_err(|error| {
                                io::Error::new(io::ErrorKind::BrokenPipe, error)
                            })?;
                        }
                        Message::C2SZombieState { ref id, .. }
                            if clients
                                .get(id)
                                .is_some_and(|client| client.address == address) =>
                        {
                            received_messages.send(message).map_err(|error| {
                                io::Error::new(io::ErrorKind::BrokenPipe, error)
                            })?;
                        }
                        Message::C2SLobbyState { ref id, .. }
                        | Message::C2SStartGame { ref id }
                            if clients
                                .get(id)
                                .is_some_and(|client| client.address == address) =>
                        {
                            received_messages.send(message).map_err(|error| {
                                io::Error::new(io::ErrorKind::BrokenPipe, error)
                            })?;
                        }
                        _ => {}
                    }
                }
            }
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

        prune_expired_clients(&mut clients, &received_messages)?;
    }
}

/// Génère un identifiant client unique de trois chiffres
fn generate_client_id(clients: &HashMap<String, ClientInfo>) -> Option<String> {
    let available_ids: Vec<usize> = (0..CLIENT_ID_COUNT)
        .filter(|number| !clients.contains_key(&format!("{number:03}")))
        .collect();

    if available_ids.is_empty() {
        return None;
    }

    let index = rand::random_range(0..available_ids.len());
    Some(format!("{:03}", available_ids[index]))
}

/// Retire les clients inactifs et informe le monde de leur départ
fn prune_expired_clients(
    clients: &mut HashMap<String, ClientInfo>,
    received_messages: &Sender<Message>,
) -> io::Result<()> {
    let now = Instant::now();

    // Récupérer les identifiants des clients inactifs
    let expired: Vec<String> = clients
        .iter()
        .filter(|(_, client)| now.duration_since(client.last_seen) >= KEEPALIVE_TIMEOUT)
        .map(|(id, _)| id.clone())
        .collect();

    // Supprimer les clients inactifs et informer le monde
    for id in expired {
        clients.remove(&id);
        received_messages
            .send(Message::S2CPlayerLeft { id })
            .map_err(|error| io::Error::new(io::ErrorKind::BrokenPipe, error))?;
    }

    Ok(())
}

/// Vérifie si un identifiant peut être accepté
fn can_register_client_id(clients: &HashMap<String, ClientInfo>, id: &str) -> bool {
    is_valid_player_id(id)
        && !clients
            .keys()
            .any(|existing| player_ids_equivalent(existing, id))
}

/// Vérifie si la partie a atteint le nombre maximal de joueurs (M12)
fn is_full(clients: &HashMap<String, ClientInfo>) -> bool {
    clients.len() >= MAX_PLAYERS
}

// Verifie si un joueur peut entrer dans la partie
// Apres le lancement, seuls les joueurs admis au lancement peuvent revenir
fn can_join_game(game_started: bool, is_known_player: bool) -> bool {
    !game_started || is_known_player
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c11_nouveau_joueur_refuse_apres_le_lancement() {
        assert!(!can_join_game(true, false));
    }
}
