//! Where a domain publishes where it keeps its mail, and what the document says, element by element.
//!
//! The document is the autoconfig format mail clients read, `clientConfig`. What is read here is
//! the few elements this build uses, exactly as the document writes them; what may be made of them
//! is the service's decision.

/// The two addresses a domain may publish at, in the order they are asked.
///
/// The subdomain first because it is what almost every provider that publishes anything uses, and
/// the well-known path second because it is where the standard says to look. Asking the second
/// first would mean a request to the domain's own website for nearly everybody.
pub(super) fn addresses(domain: &str) -> [String; 2] {
    [
        format!("https://autoconfig.{domain}/mail/config-v1.1.xml?emailaddress="),
        format!("https://{domain}/.well-known/autoconfig/mail/config-v1.1.xml"),
    ]
}

/// The kinds of answer the document comes as.
pub(super) const ACCEPTING: &str = "application/xml, text/xml";

/// What a domain's document says, before anything is made of it.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct ClientConfig {
    /// Every domain the document says it is about, lowercased, exactly as written between its tags.
    pub domains: Vec<String>,
    /// The first server the document offers for reading mail over IMAP.
    pub imap: Option<ServerEntry>,
    /// The first server it offers for sending over SMTP.
    pub smtp: Option<ServerEntry>,
}

/// One server, as the document writes it: each field the text of its element, trimmed, and
/// nothing checked.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct ServerEntry {
    pub hostname: Option<String>,
    pub port: Option<String>,
    pub socket_type: Option<String>,
}

impl ClientConfig {
    /// A document read, or nothing when it is not text.
    pub(super) fn read(document: &[u8]) -> Option<Self> {
        let text = std::str::from_utf8(document).ok()?;

        Some(Self {
            domains: every_one(&text.to_ascii_lowercase(), "domain"),
            imap: server(text, "incomingServer", "imap"),
            smtp: server(text, "outgoingServer", "smtp"),
        })
    }
}

/// The first block of a server of this kind, read.
fn server(text: &str, element: &str, kind: &str) -> Option<ServerEntry> {
    let opens = format!("<{element} type=\"{kind}\">");
    let closes = format!("</{element}>");
    let from = text.find(&opens)? + opens.len();
    let to = from + text[from..].find(&closes)?;
    let block = &text[from..to];

    Some(ServerEntry {
        hostname: first(block, "hostname"),
        port: first(block, "port"),
        socket_type: first(block, "socketType"),
    })
}

/// What the first of these elements holds, trimmed.
fn first(block: &str, element: &str) -> Option<String> {
    let opens = format!("<{element}>");
    let closes = format!("</{element}>");
    let from = block.find(&opens)? + opens.len();
    let to = from + block[from..].find(&closes)?;
    Some(block[from..to].trim().to_owned())
}

/// What every one of these elements holds, as written.
///
/// Each opening is read from, not each closing, so an element that opens inside another of its
/// kind is read as well.
fn every_one(text: &str, element: &str) -> Vec<String> {
    let opens = format!("<{element}>");
    let closes = format!("</{element}>");
    let mut found = Vec::new();
    let mut at = 0;

    while let Some(start) = text[at..].find(&opens) {
        let from = at + start + opens.len();
        let Some(length) = text[from..].find(&closes) else {
            break;
        };
        found.push(text[from..from + length].to_owned());
        at = from;
    }

    found
}
