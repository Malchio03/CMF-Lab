//! Everything the watch says, in one place, so that another language needs no other change.

pub const OPEN: &str = "Apri";
pub const PAIR: &str = "Collega";
pub const WHATSAPP: &str = "WhatsApp";
pub const SPOTIFY: &str = "Spotify";
pub const METROLIST: &str = "Metrolist";
pub const MAPS: &str = "Maps";

pub const NO_PAIRING: &str = "Da collegare";
pub const NO_PHONE: &str = "Non collegato";
pub const SEARCHING: &str = "Cerco il telefono";

pub const BUSY: &str = "Occupato, riprova";
pub const NO_ANSWER: &str = "Nessuna risposta";
pub const FAILED: &str = "Il telefono non può farlo";

pub const NOTHING_PLAYING: &str = "Niente in riproduzione";
pub const START_ON_PHONE: &str = "Avvia la musica sul telefono";
pub const NO_TITLE: &str = "Senza titolo";
pub const REQUESTED: &str = "Richiesta inviata";
pub const NO_PLAYER: &str = "L'app è chiusa sul telefono";
pub const NOT_OFFERED: &str = "L'app ora non lo permette";
pub const NO_COVER: &str = "Nessuna copertina";
pub const VOLUME: &str = "Volume";
pub const VOLUME_FIXED: &str = "Non regolabile";

pub const NO_CHATS: &str = "Nessun messaggio nuovo";
pub const CHAT_GONE: &str = "Chat chiusa sul telefono";
pub const QUICK: &str = "Rapide";
pub const WRITE: &str = "Scrivi";
pub const SEND: &str = "Invia";
/// The messenger takes no answer from here: a chat from before a restart, or one that nobody can answer.
pub const READ_ONLY: &str = "Rispondi dal telefono";
pub const SENDING: &str = "Invio in corso";
/// The messenger has it. Whether it reached the other person, only the messenger knows.
pub const SENT: &str = "Consegnato a WhatsApp";
pub const MAYBE_SENT: &str = "Controlla sul telefono";
pub const NOT_SENT: &str = "Risposta non inviata";

pub const CHOOSE: [&str; 2] = ["Avvia Google Maps", "o scegli in CMF Lab"];
pub const MAP_DATA: &str = "Dati: OpenStreetMap";
pub const FINDING: &str = "Cerco la strada per";
pub const NO_WAY: &str = "Nessuna strada per";
pub const TRYING_AGAIN: &str = "Riprovo tra poco";
pub const ARRIVED: &str = "Sei arrivato";
pub const OFF_ROUTE: &str = "Fuori percorso";
pub const REROUTING: &str = "Cerco un'altra strada";
pub const ARRIVAL: &str = "Arrivo ";
pub const END: &str = "Termina";
pub const CONFIRM: &str = "Conferma";
/// In the order of `Turn`.
pub const TURNS: [&str; 11] = [
    "Prosegui dritto",
    "Mantieni la sinistra",
    "Svolta a sinistra",
    "Tutto a sinistra",
    "Mantieni la destra",
    "Svolta a destra",
    "Tutto a destra",
    "Torna indietro",
    "Prendi la rotatoria",
    "Destinazione",
    "",
];

pub const SETTINGS: &str = "Impostazioni";
pub const VIBRATE: &str = "Vibrazione";
pub const STAY_ON: &str = "Schermo acceso";
pub const ON: &str = "Sì";
pub const OFF: &str = "No";
pub const PAIR_PHONE: &str = "Collega un telefono";
pub const FORGET_PHONE: &str = "Dimentica il telefono";
pub const FORGET_SURE: &str = "Sì, dimentica";
pub const NO_STORAGE: &str = "Memoria non disponibile";
pub const VERSION: &str = concat!("Versione ", env!("CARGO_PKG_VERSION"));

pub const CODE: &str = "Codice";
pub const WRONG_CODE: &str = "Cifra errata";
