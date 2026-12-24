//! The crate's own test suites, each holding one subject across the layers that carry it: adding an
//! account, what a message renders to, sync at full size, sending, and a pass against a scripted
//! server. Beside them, whether the development mail server is answering, which the suites and the
//! adapters' tests ask, and how a cost grows with what it reads, which the tests bounding a cost by
//! a text's length share. None of it ships.

mod accounts;
pub(crate) mod cost;
pub(crate) mod dev_mail_server;
mod rendering;
mod scale;
mod sending;
mod transcripts;
