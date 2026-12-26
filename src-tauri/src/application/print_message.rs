//! Printing the message being read, on paper or into a file, through the system's own dialog.
//!
//! The window asks with the name of the body it is showing and the lines it shows above it. What is
//! printed is that body, as it was made safe when the message was opened, under those lines: the
//! message as it was read, on white paper rather than in the window's colors.

use lyonoyl_domain::attachment::message_file_stem;

use crate::ports::printing::{Heading, PrintError, PrintPages, Printer};

/// The most lines a heading holds. The reader shows four above a message's text.
pub const MOST_ROWS: usize = 8;

/// The longest word a line is labeled with, in characters.
pub const LONGEST_LABEL: usize = 100;

/// The longest a heading's subject, or one of its lines, is, in characters. A line naming every
/// address a message was sent to runs to thousands; a heading the window writes never comes near
/// this.
pub const LONGEST_LINE: usize = 100_000;

/// The longest language tag, in characters: what the standard allows a tag of every part.
pub const LONGEST_LANGUAGE: usize = 35;

pub struct PrintMessage<P: PrintPages, R: Printer> {
    pages: P,
    printer: R,
}

impl<P: PrintPages, R: Printer> PrintMessage<P, R> {
    pub fn new(pages: P, printer: R) -> Self {
        Self { pages, printer }
    }

    /// Opens the system's dialog for printing the body held under `body`, headed by `heading`.
    ///
    /// The job is called what the message is called as a file, because that is the name a file
    /// printed from the dialog is offered under: a subject is written by whoever sent the message,
    /// and a character in it that turns text around would make that name read as another kind of
    /// file.
    pub fn execute(&self, body: &str, heading: &Heading) -> Result<(), PrintError> {
        if !one_the_window_writes(heading) {
            return Err(PrintError::NotAHeading);
        }

        let job = message_file_stem(Some(&heading.title));
        let page = self
            .pages
            .hold(body, heading, &job)
            .ok_or(PrintError::NotHeld)?;

        self.printer
            .print(body, &page, &job)
            .inspect_err(|_| self.pages.let_go(&page))
    }
}

/// Whether a heading is within what the window writes. Refused whole rather than cut: a heading cut
/// to fit says less than the message did, on paper somebody keeps.
fn one_the_window_writes(heading: &Heading) -> bool {
    let within = |text: &str, longest: usize| text.chars().count() <= longest;

    within(&heading.title, LONGEST_LINE)
        && heading.rows.len() <= MOST_ROWS
        && heading.rows.iter().all(|row| {
            !row.label.is_empty()
                && within(&row.label, LONGEST_LABEL)
                && within(&row.value, LONGEST_LINE)
        })
        && !heading.language.is_empty()
        && within(&heading.language, LONGEST_LANGUAGE)
        && heading
            .language
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-')
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::ports::printing::{Direction, HeadingRow};

    /// Holds a page for the bodies it was told of, and remembers what it held and let go.
    #[derive(Default)]
    struct Pages {
        bodies: Vec<&'static str>,
        held: RefCell<Vec<(String, Heading, String)>>,
        let_go: RefCell<Vec<String>>,
    }

    impl PrintPages for &Pages {
        fn hold(&self, body: &str, heading: &Heading, job: &str) -> Option<String> {
            if !self.bodies.contains(&body) {
                return None;
            }
            let page = format!("page of {body}");
            self.held
                .borrow_mut()
                .push((page.clone(), heading.clone(), job.to_owned()));
            Some(page)
        }

        fn let_go(&self, page: &str) {
            self.let_go.borrow_mut().push(page.to_owned());
        }
    }

    /// Answers every print with what it was set to, and remembers what it was asked.
    struct Dialog {
        answer: Result<(), PrintError>,
        asked: RefCell<Vec<(String, String, String)>>,
    }

    impl Dialog {
        fn answering(answer: Result<(), PrintError>) -> Self {
            Self {
                answer,
                asked: RefCell::new(Vec::new()),
            }
        }
    }

    impl Printer for &Dialog {
        fn print(&self, body: &str, page: &str, job: &str) -> Result<(), PrintError> {
            self.asked
                .borrow_mut()
                .push((body.to_owned(), page.to_owned(), job.to_owned()));
            self.answer
        }
    }

    fn heading() -> Heading {
        Heading {
            title: "Quarterly report".to_owned(),
            rows: vec![
                HeadingRow {
                    label: "From".to_owned(),
                    value: "Zeta Quorin <zeta@example.com>".to_owned(),
                },
                HeadingRow {
                    label: "To".to_owned(),
                    value: "kappa@example.net".to_owned(),
                },
            ],
            direction: Direction::LeftToRight,
            language: "en".to_owned(),
        }
    }

    fn pages() -> Pages {
        Pages {
            bodies: vec!["body"],
            ..Pages::default()
        }
    }

    #[test]
    fn prints_the_page_of_the_body_asked_for_under_its_heading() {
        let pages = pages();
        let dialog = Dialog::answering(Ok(()));

        PrintMessage::new(&pages, &dialog)
            .execute("body", &heading())
            .expect("printed");

        assert_eq!(
            *pages.held.borrow(),
            vec![(
                "page of body".to_owned(),
                heading(),
                "Quarterly report".to_owned()
            )]
        );
        assert_eq!(
            *dialog.asked.borrow(),
            vec![(
                "body".to_owned(),
                "page of body".to_owned(),
                "Quarterly report".to_owned()
            )]
        );
        // From here on the page is the printer's: letting go of it now would take it from under the
        // dialog that is drawing it.
        assert!(pages.let_go.borrow().is_empty());
    }

    #[test]
    fn a_page_the_dialog_did_not_take_is_let_go() {
        for refused in [PrintError::Busy, PrintError::NotStarted] {
            let pages = pages();
            let dialog = Dialog::answering(Err(refused));

            assert_eq!(
                PrintMessage::new(&pages, &dialog).execute("body", &heading()),
                Err(refused)
            );
            assert_eq!(*pages.let_go.borrow(), vec!["page of body".to_owned()]);
        }
    }

    #[test]
    fn a_body_no_longer_held_asks_nothing_of_the_dialog() {
        let pages = pages();
        let dialog = Dialog::answering(Ok(()));

        assert_eq!(
            PrintMessage::new(&pages, &dialog).execute("gone", &heading()),
            Err(PrintError::NotHeld)
        );
        assert!(dialog.asked.borrow().is_empty());
    }

    #[test]
    fn the_job_is_called_what_the_message_is_called_as_a_file() {
        let pages = pages();
        let dialog = Dialog::answering(Ok(()));
        let mut turned = heading();
        // A subject that would read as a picture's name: the character turns what follows around.
        turned.title = "invoice\u{202e}gpj.exe: Q3/Q4".to_owned();

        PrintMessage::new(&pages, &dialog)
            .execute("body", &turned)
            .expect("printed");

        assert_eq!(dialog.asked.borrow()[0].2, "invoicegpj.exe Q3 Q4");
        // The page is called the same, which is the name the system offers a file printed from it
        // under where it reads the page's own title rather than the job's.
        assert_eq!(pages.held.borrow()[0].2, "invoicegpj.exe Q3 Q4");
        // The heading keeps the subject as it was written: it is printed as text, not as a name.
        assert_eq!(pages.held.borrow()[0].1.title, turned.title);
    }

    #[test]
    fn a_heading_at_its_bounds_is_printed_and_one_past_them_is_refused() {
        let at_the_bounds = Heading {
            title: "s".repeat(LONGEST_LINE),
            rows: (0..MOST_ROWS)
                .map(|_| HeadingRow {
                    label: "l".repeat(LONGEST_LABEL),
                    value: "v".repeat(LONGEST_LINE),
                })
                .collect(),
            direction: Direction::RightToLeft,
            language: "a".repeat(LONGEST_LANGUAGE),
        };
        let past = |change: fn(&mut Heading)| {
            let mut heading = at_the_bounds.clone();
            change(&mut heading);
            heading
        };

        let pages = pages();
        let dialog = Dialog::answering(Ok(()));
        let printing = PrintMessage::new(&pages, &dialog);
        assert_eq!(printing.execute("body", &at_the_bounds), Ok(()));

        for refused in [
            past(|heading| heading.title.push('s')),
            past(|heading| heading.rows.push(heading.rows[0].clone())),
            past(|heading| heading.rows[1].label.push('l')),
            past(|heading| heading.rows[1].value.push('v')),
            past(|heading| heading.rows[0].label.clear()),
            past(|heading| heading.language.push('a')),
            past(|heading| heading.language.clear()),
            past(|heading| heading.language = "en\"><x".to_owned()),
        ] {
            assert_eq!(
                printing.execute("body", &refused),
                Err(PrintError::NotAHeading)
            );
        }
        // Nothing was held for the ones refused: only the heading at the bounds reached the store.
        assert_eq!(pages.held.borrow().len(), 1);
    }

    #[test]
    fn bounds_count_letters_and_not_bytes() {
        let pages = pages();
        let dialog = Dialog::answering(Ok(()));
        let mut wide = heading();
        // Three bytes each: a bound in bytes would refuse this at a third of its length.
        wide.rows[0].label = "標".repeat(LONGEST_LABEL);

        assert_eq!(
            PrintMessage::new(&pages, &dialog).execute("body", &wide),
            Ok(())
        );
    }
}
