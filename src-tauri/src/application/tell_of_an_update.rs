//! Whether to tell somebody outside the window that a newer version is out.
//!
//! The strip in the sidebar says it inside the window. This says it through the system's notices
//! to somebody who is looking at something else, once for each version, with a button that installs
//! it where the system draws one. Everything here is a question with no I/O of its own, which is why
//! it is tested without a desktop.

use lyonoyl_domain::preferences::NewMailNotice;
use lyonoyl_domain::version::Version;

use crate::ports::attention::Attention;
use crate::ports::notifier::{Notice, Notifier, NotifyError, Offers};
use crate::ports::settings_repository::PreferencesRepository;
use crate::ports::updates::UpdatesTold;

/// Why nothing was shown. Not an error: each is an ordinary answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Silent {
    /// The version is not newer than the one running, so there is no update to tell of.
    NotNewer,
    /// The person is looking at the window, where the strip says it already.
    TheyAreLooking,
    /// The settings could not be read. Silence is the careful answer: a store that will not open is
    /// no reason to interrupt somebody who may have turned looking off.
    SettingsUnreadable,
    /// Notifications are set to *Never* in the settings, which is every notification, this one too.
    TheyAskedNotToBe,
    /// This copy does not look for updates on its own, so it tells nobody of one.
    NotLookingOnItsOwn,
    /// A notice has said so already, of this version or a newer one.
    ToldBefore,
}

/// What a notice about an update says, handed over by the window in the language the person chose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateWords {
    /// The sentence saying the version is out, with the version in it.
    pub out: String,
    /// What the button that installs it says.
    pub install: String,
}

/// Decides, and tells the system if the answer is yes.
pub struct TellOfAnUpdate<S: PreferencesRepository, A: Attention, N: Notifier, T: UpdatesTold> {
    settings: S,
    attention: A,
    notifier: N,
    told: T,
    /// The product's name, read from the build: what the notice is headed by.
    product: String,
    /// The version running, which a version told of has to be newer than.
    running: Version,
}

impl<S: PreferencesRepository, A: Attention, N: Notifier, T: UpdatesTold>
    TellOfAnUpdate<S, A, N, T>
{
    pub fn new(
        settings: S,
        attention: A,
        notifier: N,
        told: T,
        product: impl Into<String>,
        running: Version,
    ) -> Self {
        Self {
            settings,
            attention,
            notifier,
            told,
            product: product.into(),
            running,
        }
    }

    /// `version` is the one the strip has just taken, found by this copy looking on its own.
    ///
    /// Once for each version, written down once a notice says it: somebody who let one notice go
    /// by is not asked about the same version on every start for ever. Asked while somebody looks at
    /// the window, it says nothing and writes nothing down, since the strip says it there; the next
    /// look that finds the version while they are elsewhere tells them.
    pub fn execute(
        &self,
        version: Version,
        words: &UpdateWords,
    ) -> Result<Result<(), Silent>, NotifyError> {
        if version <= self.running {
            return Ok(Err(Silent::NotNewer));
        }

        // Asked before the settings, because it is the cheaper question and the commoner answer.
        if self.attention.has_it() {
            return Ok(Err(Silent::TheyAreLooking));
        }

        let Ok(preferences) = self.settings.load() else {
            return Ok(Err(Silent::SettingsUnreadable));
        };

        if preferences.new_mail_notice() == NewMailNotice::Never {
            return Ok(Err(Silent::TheyAskedNotToBe));
        }

        if !preferences.look_for_updates().looks_on_its_own() {
            return Ok(Err(Silent::NotLookingOnItsOwn));
        }

        // A newer version told of covers this one too: a release taken back leaves the version
        // before it on offer, and that one was told of already.
        if self.told.last_told().is_some_and(|told| told >= version) {
            return Ok(Err(Silent::ToldBefore));
        }

        self.notifier.show(&Notice {
            title: self.product.clone(),
            body: words.out.clone(),
            offers: Some(Offers::ToInstall {
                said: words.install.clone(),
            }),
        })?;

        self.told.remember_told(version);

        Ok(Ok(()))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use lyonoyl_domain::preferences::{LookForUpdates, Preferences};

    use super::*;
    use crate::ports::settings_repository::SettingsError;

    /// The settings as a test sets them, or a store that will not open.
    struct Settings(Option<(LookForUpdates, NewMailNotice)>);

    impl PreferencesRepository for Settings {
        fn load(&self) -> Result<Preferences, SettingsError> {
            self.0
                .map(|(looking, notices)| {
                    Preferences::default()
                        .with_look_for_updates(looking)
                        .with_new_mail_notice(notices)
                })
                .ok_or(SettingsError::Unavailable)
        }

        fn save(&self, _preferences: &Preferences) -> Result<(), SettingsError> {
            unreachable!("telling of an update changes no setting")
        }
    }

    struct Looking(bool);

    impl Attention for Looking {
        fn has_it(&self) -> bool {
            self.0
        }
    }

    /// What reached the system, and whether it took it.
    #[derive(Default)]
    struct Shown {
        notices: Mutex<Vec<Notice>>,
        refuses: bool,
    }

    impl Notifier for &Shown {
        fn show(&self, notice: &Notice) -> Result<(), NotifyError> {
            if self.refuses {
                return Err(NotifyError::Refused);
            }
            self.notices.lock().expect("test lock").push(notice.clone());
            Ok(())
        }
    }

    /// The mark, as the updater keeps it.
    #[derive(Default)]
    struct Told(Mutex<Option<Version>>);

    impl UpdatesTold for Told {
        fn last_told(&self) -> Option<Version> {
            *self.0.lock().expect("test lock")
        }

        fn remember_told(&self, version: Version) {
            *self.0.lock().expect("test lock") = Some(version);
        }
    }

    fn version(written: &str) -> Version {
        Version::parse(written).expect("a version")
    }

    fn words() -> UpdateWords {
        UpdateWords {
            out: "Version 1.2.0 is out".to_owned(),
            install: "Install".to_owned(),
        }
    }

    fn telling<'a>(
        looking: bool,
        settings: Option<LookForUpdates>,
        shown: &'a Shown,
        told: &'a Told,
    ) -> TellOfAnUpdate<Settings, Looking, &'a Shown, &'a Told> {
        TellOfAnUpdate::new(
            Settings(settings.map(|looking| (looking, NewMailNotice::Inbox))),
            Looking(looking),
            shown,
            told,
            "Lyonoyl Mail",
            version("1.1.0"),
        )
    }

    fn shown_of(shown: &Shown) -> Vec<Notice> {
        shown.notices.lock().expect("test lock").clone()
    }

    #[test]
    fn somebody_elsewhere_is_told_once_with_a_button_that_installs_it() {
        let (shown, told) = (Shown::default(), Told::default());

        let said = telling(false, Some(LookForUpdates::OnceADay), &shown, &told)
            .execute(version("1.2.0"), &words())
            .expect("shown");

        assert_eq!(said, Ok(()));
        assert_eq!(
            shown_of(&shown),
            vec![Notice {
                title: "Lyonoyl Mail".to_owned(),
                body: "Version 1.2.0 is out".to_owned(),
                offers: Some(Offers::ToInstall {
                    said: "Install".to_owned(),
                }),
            }]
        );
        assert_eq!(told.last_told(), Some(version("1.2.0")));
    }

    #[test]
    fn the_same_version_is_not_told_of_twice() {
        let (shown, told) = (Shown::default(), Told::default());
        let tell = telling(false, Some(LookForUpdates::OnceADay), &shown, &told);

        assert_eq!(tell.execute(version("1.2.0"), &words()), Ok(Ok(())));
        assert_eq!(
            tell.execute(version("1.2.0"), &words()),
            Ok(Err(Silent::ToldBefore))
        );
        assert_eq!(shown_of(&shown).len(), 1, "one version, one notice");
    }

    #[test]
    fn a_newer_version_than_the_one_told_of_is_told_of() {
        let (shown, told) = (Shown::default(), Told::default());
        told.remember_told(version("1.2.0"));

        let said = telling(false, Some(LookForUpdates::OnceADay), &shown, &told)
            .execute(version("1.2.1"), &words());

        assert_eq!(said, Ok(Ok(())));
        assert_eq!(shown_of(&shown).len(), 1);
        assert_eq!(told.last_told(), Some(version("1.2.1")));
    }

    #[test]
    fn a_version_older_than_the_one_told_of_is_not_told_of() {
        // A release taken back leaves the one before it on offer, which was told of already.
        let (shown, told) = (Shown::default(), Told::default());
        told.remember_told(version("1.3.0"));

        let said = telling(false, Some(LookForUpdates::OnceADay), &shown, &told)
            .execute(version("1.2.0"), &words());

        assert_eq!(said, Ok(Err(Silent::ToldBefore)));
        assert!(shown_of(&shown).is_empty());
        assert_eq!(
            told.last_told(),
            Some(version("1.3.0")),
            "the mark went back"
        );
    }

    #[test]
    fn nobody_looking_at_the_window_is_told_of_it_there_and_nothing_is_written_down() {
        let (shown, told) = (Shown::default(), Told::default());

        let said = telling(true, Some(LookForUpdates::OnceADay), &shown, &told)
            .execute(version("1.2.0"), &words());

        assert_eq!(said, Ok(Err(Silent::TheyAreLooking)));
        assert!(shown_of(&shown).is_empty());
        assert_eq!(
            told.last_told(),
            None,
            "a version nobody was told of counted as told"
        );
    }

    #[test]
    fn a_copy_that_does_not_look_on_its_own_tells_nobody() {
        for setting in [LookForUpdates::NotAsked, LookForUpdates::Never] {
            let (shown, told) = (Shown::default(), Told::default());

            let said =
                telling(false, Some(setting), &shown, &told).execute(version("1.2.0"), &words());

            assert_eq!(said, Ok(Err(Silent::NotLookingOnItsOwn)), "{setting:?}");
            assert!(shown_of(&shown).is_empty(), "{setting:?}");
            assert_eq!(told.last_told(), None, "{setting:?}");
        }
    }

    #[test]
    fn nobody_who_set_notifications_to_never_is_told() {
        let (shown, told) = (Shown::default(), Told::default());
        let tell = TellOfAnUpdate::new(
            Settings(Some((LookForUpdates::OnceADay, NewMailNotice::Never))),
            Looking(false),
            &shown,
            &told,
            "Lyonoyl Mail",
            version("1.1.0"),
        );

        let said = tell.execute(version("1.2.0"), &words());

        assert_eq!(said, Ok(Err(Silent::TheyAskedNotToBe)));
        assert!(shown_of(&shown).is_empty());
        assert_eq!(
            told.last_told(),
            None,
            "turned back on, the version is told of"
        );
    }

    #[test]
    fn settings_that_cannot_be_read_tell_nobody() {
        let (shown, told) = (Shown::default(), Told::default());

        let said = telling(false, None, &shown, &told).execute(version("1.2.0"), &words());

        assert_eq!(said, Ok(Err(Silent::SettingsUnreadable)));
        assert!(shown_of(&shown).is_empty());
    }

    #[test]
    fn a_version_no_newer_than_the_one_running_is_no_update() {
        for written in ["1.1.0", "1.0.9", "0.9.0"] {
            let (shown, told) = (Shown::default(), Told::default());

            let said = telling(false, Some(LookForUpdates::OnceADay), &shown, &told)
                .execute(version(written), &words());

            assert_eq!(said, Ok(Err(Silent::NotNewer)), "{written}");
            assert!(shown_of(&shown).is_empty(), "{written}");
            assert_eq!(told.last_told(), None, "{written}");
        }
    }

    #[test]
    fn a_notice_the_system_refused_is_not_counted_as_told() {
        // The next look that finds the version tells of it again, rather than never.
        let shown = Shown {
            refuses: true,
            ..Shown::default()
        };
        let told = Told::default();

        let said = telling(false, Some(LookForUpdates::OnceADay), &shown, &told)
            .execute(version("1.2.0"), &words());

        assert_eq!(said, Err(NotifyError::Refused));
        assert_eq!(told.last_told(), None);
    }
}
