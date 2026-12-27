pub mod attaching;
pub mod desktop;
/// Fixtures only, now that nothing shipped invents mail: a development account is filled by its
/// server like anybody else's. Compiled out of the application entirely.
#[cfg(test)]
pub mod fake_provider;
pub mod html;
pub mod http;
pub mod imap;
pub mod journal;
pub mod net;
pub mod rounds;
/// A made-up mailbox for the build made for screenshots, and for the tests of it. Compiled out of
/// every other build.
#[cfg(any(test, feature = "screenshots"))]
pub mod scene;
pub mod secure_storage;
pub mod sign_in;
pub mod smtp;
pub mod sqlite;
pub mod updates;
