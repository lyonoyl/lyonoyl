// The build made for screenshots reads its mail from the scene it plays, and the code that reaches
// a server is in it all the same, unused: that is the build being what it is, not code to remove.
#![cfg_attr(feature = "screenshots", allow(dead_code))]

mod application;
mod bootstrap;
mod commands;
mod infrastructure;
mod ports;
mod read_model;
#[cfg(test)]
mod testing;

/// What the fuzzer in `tests/fuzz/` calls, and no build but the fuzzer's holds.
#[cfg(fuzzing)]
pub mod fuzzing {
    pub use crate::infrastructure::html::asked_of_any_message::{
        a_link, a_listing, a_markup, a_message,
    };
}

use application::settings::PendingGeometry;
use bootstrap::Storage;
use infrastructure::html::serving::BodyBeingRead;
use infrastructure::rounds::schedule::InFlight;
use infrastructure::secure_storage::cache::CachedCredentials;
use infrastructure::secure_storage::SecretStore;

/// The credential store the application uses: whichever this device has, asked once per account
/// per run.
pub type Credentials = CachedCredentials<SecretStore>;
use tauri::{Manager, RunEvent};

pub struct AppState {
    pub storage: Storage,
    /// Window geometry waiting to be written. Shared by the window events and the exit hook.
    pub geometry: PendingGeometry,
    /// The accounts being read right now. Shared by the scheduler and the refresh command, so one
    /// account is never read twice at the same time.
    pub in_flight: InFlight,
    /// How far the reading happening right now has got, for the line at the foot of the window.
    pub how_far: crate::infrastructure::rounds::progress::HowFarAlong,
    /// How many conversations reading mail may be open at once: a place for each pass a person's
    /// window has underway, and for each conversation such a pass opens beside its own while a place
    /// is free.
    ///
    /// The same width a background round uses, and here for the same reason: a window that asks
    /// about a hundred mailboxes has asked for a hundred connections unless something says
    /// otherwise. Asked for one at a time by the window instead, one slow server would hold up every
    /// account behind it.
    pub reading_at_once: std::sync::Arc<tokio::sync::Semaphore>,
    /// Tells an account's server what a person just did, a moment after they did it. Empty while
    /// there is no storage to read into, and filled once when there is: at the start, or when a
    /// device whose secrets are in a file of its own has that file opened.
    pub pushes: std::sync::OnceLock<crate::infrastructure::rounds::pushes::Pushes>,
    /// Files chosen for a message that has not been sent yet. Never crosses to the window.
    pub attaching: crate::infrastructure::attaching::FilesBeingAttached,
    /// Where the files last dropped on the window lie, on Linux. Never crosses to the window, which
    /// names each by a token.
    pub dropped: crate::infrastructure::desktop::dropping::DroppedOnWindow,
    /// The newest state of the message being written, as the window noted it, for the end of the
    /// application to write down. Shared by the commands that note, keep and throw away a draft and
    /// hand a message to the outbox, and by the run callback below.
    pub being_written: crate::application::keep_at_the_end::BeingWritten,
    /// The people the account last written from has written to, kept between the keys typed into
    /// a line of addresses. Never crosses to the window whole: the window is told who is offered.
    pub correspondents: std::sync::Arc<crate::read_model::correspondents::Correspondents>,
    /// The interface's own words, handed over so a notification can be raised without it.
    pub words: crate::infrastructure::desktop::words::InterfaceWords,
    /// Gathers arrivals so a hundred mailboxes finishing at once ring once.
    pub bell: crate::infrastructure::rounds::bell::Bell,
    /// Whether the window has the focus of the system, as its events last reported.
    ///
    /// Read when the bell has something to say, on a thread of its own, which is why it is a flag
    /// here rather than a question asked of the window: the window can only be asked from the
    /// thread that owns it, and by then that thread is elsewhere.
    pub attention: crate::infrastructure::desktop::attention::Focus,
    /// Passwords already read from this device's secret store this run. Shared with the background
    /// rounds, so the store is asked once per account rather than once per pass.
    pub credentials: Credentials,
    /// Where this device keeps its secrets, and whether it can be reached yet. The interface asks,
    /// because a device with no system store keeps the key its databases are written under in a
    /// file, and nothing opens until a master password is given.
    pub secrets: SecretStore,
    /// The ways of signing in through the browser this build offers, and the sign-in underway.
    pub signing_in: crate::application::sign_in::underway::SigningIn,
    /// The body of the message being read, waiting for the frame that will show it. Never handed
    /// across IPC: what the interface gets is the address it is served at.
    pub bodies: BodyBeingRead,
    /// The thread the event loop runs on, taken while standing on it.
    ///
    /// A system dialog is raised there and nowhere else. A command already on that thread would
    /// wait for itself, so the one place that knows the answer records it here.
    pub event_loop: std::thread::ThreadId,
}

/// Every command the window may call. One list: a command that reached only one build
/// would be missing from the other, and nothing compares them.
fn handler() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        commands::workspace::get_workspace_overview,
        commands::accounts::default_port_for,
        commands::accounts::test_account_connection,
        commands::accounts::find_server_settings,
        commands::accounts::servers_here,
        commands::recovery::set_aside_local_storage,
        commands::recovery::restart_after_setting_aside,
        commands::accounts::add_account,
        commands::accounts::change_account,
        commands::accounts::name_account,
        commands::sign_in::sign_in_offered,
        commands::sign_in::add_signed_in_account,
        commands::sign_in::sign_in_again,
        commands::sign_in::stop_signing_in,
        commands::updates::look_for_an_update,
        commands::updates::tell_of_an_update,
        commands::updates::install_the_update,
        commands::updates::what_changed,
        commands::updates::changes_seen,
        commands::updates::restart_into_the_new_version,
        commands::accounts::remove_account,
        commands::accounts::what_is_held,
        commands::settings::show_where_the_journal_writes,
        commands::settings::open_the_support_page,
        commands::about::about_this_copy,
        commands::about::open_the_project_page,
        commands::settings::system_languages,
        commands::accounts::account_presets,
        commands::accounts::account_hint,
        commands::licences::licences,
        commands::notify::set_notification_words,
        commands::menu::set_menu_words,
        commands::menu::set_menu_undo_offered,
        commands::menu::set_menu_print_offered,
        commands::menu::set_menu_only_unread,
        commands::menu::set_menu_message_offered,
        commands::title_bar::press_title_bar,
        commands::title_bar::double_click_title_bar,
        commands::accounts::get_account_settings,
        commands::account_groups::list_account_groups,
        commands::account_groups::create_account_group,
        commands::account_groups::rename_account_group,
        commands::account_groups::remove_account_group,
        commands::account_groups::place_account_in_group,
        commands::account_groups::reorder_accounts,
        commands::account_groups::arrange_sidebar,
        commands::message::opening_message,
        commands::account_groups::set_account_group_collapsed,
        commands::account_groups::sort_account_group,
        commands::settings::get_preferences,
        commands::settings::set_preference,
        commands::settings::app_icons_wearable,
        commands::settings::get_pane_widths,
        commands::settings::set_pane_width,
        commands::settings::get_sidebar_folded,
        commands::settings::set_sidebar_folded,
        commands::list::get_view_window,
        commands::list::get_conversation,
        commands::mailboxes::get_mailbox_tree,
        commands::folders::make_folder,
        commands::folders::rename_folder,
        commands::folders::delete_folder,
        commands::mailboxes::set_account_collapsed,
        commands::signatures::set_signature,
        commands::sync::sync_account,
        commands::message::get_message,
        commands::message::save_message,
        commands::message::save_attachment,
        commands::message::open_attachment,
        commands::list::get_view_members,
        commands::list::get_next_unread,
        commands::act::mark_message_read,
        commands::act::mark_messages_read,
        commands::act::flag_messages,
        commands::act::unflag_conversations,
        commands::act::move_message,
        commands::act::move_messages,
        commands::act::archive_message,
        commands::act::archive_messages,
        commands::act::junk_messages,
        commands::act::delete_message,
        commands::act::delete_messages,
        commands::act::empty_folder,
        commands::act::emptying_takes,
        commands::act::try_action_again,
        commands::act::undo_action,
        commands::act::undo_actions,
        commands::activity::how_things_are,
        commands::activity::what_is_being_read,
        commands::body::open_message_body,
        commands::body::open_original_body,
        commands::body::close_message_body,
        commands::printing::print_message,
        commands::body::open_link,
        commands::body::ask_about_a_written_link,
        commands::message::copy_of_sent,
        commands::mail_links::take_arrived_mail_link,
        commands::mail_links::write_from_link,
        commands::mail_links::mail_links_shown,
        commands::mail_links::mail_links_offered,
        commands::mail_links::take_mail_links,
        commands::secrets::get_secret_store_state,
        commands::secrets::choose_master_password,
        commands::secrets::unlock_secrets,
        commands::compose::send_message,
        commands::attaching::attach_file,
        commands::attaching::attach_dropped_file,
        commands::attaching::dropped_files,
        commands::attaching::attach_dropped_by_token,
        commands::attaching::forget_attachment,
        commands::attaching::mentions_attachment,
        commands::compose::answer_audience,
        commands::compose::forward_message,
        commands::compose::keep_draft,
        commands::compose::note_draft,
        commands::compose::forget_noted_draft,
        commands::compose::kept_drafts,
        commands::compose::sent_here,
        commands::compose::suggest_recipients,
        commands::compose::latest_draft,
        commands::compose::reopen_draft,
        commands::compose::discard_draft,
    ]
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Before anything opens a file. Windows sets a process no limit of this kind.
    #[cfg(unix)]
    infrastructure::desktop::open_files::allow_enough();

    let builder = bootstrap::serve_message_bodies(tauri::Builder::default());

    builder
        // First, before anything else is set up: a second copy of this application must stop
        // before it opens a database, not after.
        //
        // Two copies over one profile is not untidiness. `profile.sqlite3` holds the only copy of
        // the accounts, the settings and the queue of what a person asked for; each copy would
        // hold its own watch on every account; and both would take instructions from the same
        // queue and tell the server the same thing twice. The queue defends itself as well — what
        // one round takes, another does not see — and this is the layer that means it never has
        // to.
        //
        // What the second copy does instead is bring the first one forward, which is what somebody
        // opening an application that is already open meant to happen. On Windows and Linux a mail
        // link somebody followed elsewhere arrives the same way, as the second copy's argument,
        // and is handed on to the first.
        .plugin(tauri_plugin_single_instance::init(
            |app, arguments, _cwd| {
                for argument in &arguments {
                    commands::mail_links::arrived(app, argument);
                }
                bootstrap::window::bring_forward(app);
            },
        ))
        .plugin(tauri_plugin_opener::init())
        // Registered so Rust can raise one. The window is granted no permission for it — the
        // capabilities file names the three core permissions the window uses and nothing else —
        // because the window never asks: what is shown is decided in Rust, from a count the
        // window never sees.
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            // A mail link this copy was started for, on Windows and Linux: the system names it as
            // an argument. Kept until the window takes it; an argument that is not one is passed
            // over, and one that is not text cannot be one.
            for argument in std::env::args_os().filter_map(|argument| argument.into_string().ok()) {
                commands::mail_links::arrived(app.handle(), &argument);
            }

            // Storage failure must not prevent the window from appearing: the UI shows a recovery
            // screen instead. Only a failure to resolve the data directory is fatal here.
            let app_data_dir = bootstrap::data_directory(app.handle())?;

            // The build made for screenshots and the one that shows the first start begin from
            // nothing every time, in a folder of their own that no other build opens: the first
            // writes its scene into it again, dated from now, and the second meets it as a person
            // starting the application for the first time does.
            #[cfg(any(feature = "screenshots", feature = "clean"))]
            bootstrap::start_over(&app_data_dir)?;

            // Before anything that could want to say something. The folder is beside the databases
            // because that is the folder the owner already knows about, and how much is written is
            // asked for from outside rather than compiled in: `LYONOYL_LOG=detail` for a terminal,
            // and a file called `detail` in the folder itself for somebody who has never opened
            // one — which is also the only way to turn it up on the run where the profile will not
            // open, and that is the run where it is wanted.
            let how_much = how_much_to_write_down(&app_data_dir);
            let _ = infrastructure::journal::install(&app_data_dir, how_much);

            let how_far = crate::infrastructure::rounds::progress::HowFarAlong::default();
            let in_flight = InFlight::reporting_to(how_far.clone());
            let reading_at_once = std::sync::Arc::new(tokio::sync::Semaphore::new(
                crate::infrastructure::rounds::schedule::AT_ONCE,
            ));
            // Before the databases, because they are opened with the key it holds — and chosen by
            // them, because that key stays in the store it was made in.
            //
            // Gathered into their own folder first: what is beside the profile decides both.
            let (databases, refused) = bootstrap::gather_the_databases(&app_data_dir);
            let secrets = bootstrap::the_store_for(&databases);

            // What the start costs, step by step. Without these the journal's first entry is the
            // first pass over a mailbox, and every second a window spends before that belongs to
            // no record at all.
            let starting = std::time::Instant::now();
            let step = |what: &'static str, since: &mut std::time::Instant| {
                use crate::ports::journal::{Journal, Note, Value};

                let journal = crate::infrastructure::journal::journal();
                if journal.keeps(Note::Detail) {
                    journal.write_down(
                        Note::Detail,
                        what,
                        &[("took", Value::Millis(since.elapsed().as_millis() as u64))],
                    );
                }
                *since = std::time::Instant::now();
            };

            let mut since = starting;
            let (storage, key_on_its_way) = match refused {
                Some(refused) => (refused, None),
                None => bootstrap::open_storage(&databases, &secrets),
            };
            // The ways of signing in through the browser this build offers, built once: the rounds
            // buy access tokens through them for as long as the run lasts.
            let sign_in_services = bootstrap::sign_in::sign_in_services(
                tauri::async_runtime::handle().inner().clone(),
            );
            let credentials = CachedCredentials::new(secrets.clone())
                .signing_in_through(bootstrap::sign_in::account_providers(&sign_in_services));

            // Mail arrives without anyone asking for it. Nothing runs until the window is up, so a
            // slow server cannot delay the first paint.
            // Made here so the background rounds and the state hold the same one.
            let bell = crate::infrastructure::rounds::bell::Bell::default();

            step("start.storage", &mut since);

            // A device whose secrets are in a file opens its databases when that file is opened,
            // and starts what runs on them then. Started now, it would only write down that nothing
            // ever started.
            #[cfg(not(feature = "screenshots"))]
            let pushes = match storage.is_ready() || secrets.master_password().is_none() {
                true => bootstrap::start_background_sync(
                    app.handle(),
                    &storage,
                    in_flight.clone(),
                    credentials.sharing(secrets.clone()),
                    bell.clone(),
                    std::sync::Arc::clone(&reading_at_once),
                ),
                false => None,
            };

            // The build made for screenshots reads its scene once, with the pass every account is
            // read with, and starts nothing that would read again: no round, no watch, no push.
            #[cfg(feature = "screenshots")]
            let pushes: Option<infrastructure::rounds::pushes::Pushes> = {
                bootstrap::scene::play(app.handle(), &storage, &secrets)?;
                None
            };

            bootstrap::ring_when_there_is_something_to_say(app.handle(), bell.clone());

            // What a run that did not end cleanly left with the system: nothing in this run can
            // answer those notices' buttons. The system keeps each application's notices apart, so
            // the build made for screenshots, under an identifier of its own, touches only its own.
            infrastructure::desktop::notification::clear_what_an_earlier_run_left();

            // The copies of files an earlier run opened, which the programs showing them have had
            // for as long as that run lasted. Before the window is up, so before this run opens any.
            if let Ok(opened) = bootstrap::opened_files(app.handle()) {
                infrastructure::desktop::opening::clear_what_an_earlier_run_opened(&opened);
            }

            // What an update left beside the program it replaced, which Windows would not let go
            // while the copy that put it there ran. Off this thread: the window does not wait.
            infrastructure::updates::clear_what_an_update_left();

            // The menu's own items, once the window has named them: the settings item, which the
            // window opens the way its own keys do, and Undo, which the window answers as it
            // answers the key — while it is the window in front. With a file dialog in front, or the
            // window minimized, Undo is about what the person is looking at, and a message taken
            // back behind it would be taken back where nobody sees.
            //
            // The Message menu's items the same way, and for the same reason: an item chosen behind
            // what the person is looking at would act on a message nobody sees.
            app.on_menu_event(|app, event| {
                use tauri::Emitter;

                let in_front = || {
                    app.get_webview_window("main")
                        .and_then(|window| window.is_focused().ok())
                        .unwrap_or(false)
                };

                if event.id() == commands::menu::SETTINGS {
                    let _ = app.emit(commands::menu::OPEN_SETTINGS, ());
                } else if event.id() == commands::menu::ABOUT {
                    // The panel is drawn in the window, so the window comes forward with it: chosen
                    // with the window minimized, it would open where nobody sees it.
                    bootstrap::window::bring_forward(app);
                    let _ = app.emit(commands::menu::OPEN_ABOUT, ());
                } else if event.id() == commands::menu::ONLY_UNREAD {
                    // The system has moved the mark already. It goes back to what the list shows,
                    // and the window says what that is once it has changed it — while it is the
                    // window in front, as Undo is: a list changed behind a file dialog changes where
                    // nobody sees.
                    #[cfg(target_os = "macos")]
                    let _ = crate::infrastructure::desktop::menu_bar::check_only_unread(
                        app, None, None,
                    );
                    if in_front() {
                        let _ = app.emit(commands::menu::ONLY_UNREAD_ASKED, ());
                    }
                } else if event.id() == commands::menu::UNDO {
                    if in_front() {
                        let _ = app.emit(commands::menu::UNDO_ASKED, ());
                    }
                } else if event.id() == commands::menu::PRINT {
                    if in_front() {
                        let _ = app.emit(commands::menu::PRINT_ASKED, ());
                    }
                } else if let Some(asked) = commands::menu::message_asked(event.id().as_ref()) {
                    if in_front() {
                        let _ = app.emit(commands::menu::MESSAGE_ASKED, asked);
                    }
                }
            });

            app.manage(AppState {
                storage,
                pushes: pushes.map(std::sync::OnceLock::from).unwrap_or_default(),
                geometry: PendingGeometry::default(),
                attaching: crate::infrastructure::attaching::FilesBeingAttached::default(),
                dropped: crate::infrastructure::desktop::dropping::DroppedOnWindow::default(),
                being_written: crate::application::keep_at_the_end::BeingWritten::default(),
                correspondents: std::sync::Arc::default(),
                words: crate::infrastructure::desktop::words::InterfaceWords::default(),
                bell,
                attention: crate::infrastructure::desktop::attention::Focus::assuming_it_does(),
                in_flight,
                how_far: how_far.clone(),
                reading_at_once,
                credentials,
                secrets,
                signing_in: bootstrap::sign_in::signing_in(sign_in_services),
                bodies: BodyBeingRead::default(),
                // Setup runs on the thread that goes on to run the event loop, so this is the
                // one place in the application where the answer is known rather than assumed.
                event_loop: std::thread::current().id(),
            });

            // A key the store had not handed over when the start stopped waiting: the system may
            // still be asking a person, and the databases open the moment they answer.
            if let Some(coming) = key_on_its_way {
                bootstrap::open_when_the_key_arrives(app.handle().clone(), coming);
            }

            // Whatever was unread when this was last closed. Drawn once here, and after that only
            // when a pass reports: without this the icon is bare until mail moves, so somebody who
            // left unread mail behind opens the application to an icon saying there is none.
            bootstrap::redraw_the_badge(app.handle());

            // Asking the engine what it does, instead of starting. Three of the four rendering layers
            // are properties of a webview this project has never run, and `docs/platforms/differences.md`
            // carries a column of rows marked reasoned rather than measured because of it. This
            // turns them into numbers that mean the same thing on every platform, and it is a
            // thing that can be run again after the engine updates.
            #[cfg(debug_assertions)]
            if std::env::var_os(bootstrap::engine_probe::ASKED_FOR)
                .is_some_and(|asked| !asked.is_empty())
            {
                use tauri::Manager;

                let bodies = app.state::<AppState>().bodies.clone();

                // Opens the frame and returns: the waiting is on a thread of its own, because this
                // runs on the thread that becomes the event loop and waiting here means nothing
                // ever pumps the webview.
                if let Err(why) = bootstrap::engine_probe::ask_the_engine(app.handle(), &bodies) {
                    bootstrap::engine_probe::write_down(&Err(why));
                    std::process::exit(1);
                }
                return Ok(());
            }

            // Built here, after the state it reads from is in place: a window can only be given a
            // navigation handler as it is made, and this one refuses everything except the
            // application's own pages and the scheme a message body is served on. A link inside a
            // message is refused too — which is what keeps the message on screen while the person
            // is asked about it.
            let handle = app.handle().clone();
            let mode = bootstrap::window::build(app.handle(), move |name| {
                bootstrap::link_followed(&handle, name);
            })?;

            if let Some(window) = app.get_webview_window("main") {
                step("start.window", &mut since);
                bootstrap::window::restore_and_show(&window, mode);
                bootstrap::window::persist_on_change(&window);
                bootstrap::window::put_away_printing_with(&window);
                #[cfg(target_os = "linux")]
                bootstrap::window::hear_what_is_dropped(&window);
                // The picture chosen in the settings, from the start rather than once the window
                // has asked for anything.
                bootstrap::window::wear_the_chosen_icon(app.handle());
            }
            Ok(())
        })
        .invoke_handler(handler())
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|app, event| {
            // The only hook that sees every way out the application is told of, on every platform.
            // macOS makes it necessary rather than merely tidy: Cmd+Q terminates the application
            // without ever reaching the window's CloseRequested, and without `ExitRequested`
            // either — only `Exit` comes, and so it does for logging out, there and on Windows. A
            // Linux desktop tells the application nothing as its session ends, so logging out
            // there reaches neither event (`docs/platforms/differences.md`).
            //
            // The message being written goes first: it is the one thing here somebody typed, and
            // once the end has begun, the window that could have kept it cannot be asked anything.
            // Whichever of the two events comes second finds it written and does nothing. Neither
            // is ever held off here: a run that went on after this had written down what was being
            // written would keep nothing of that message at the next way out.
            // A mail link the system hands over, the one this application was started for or one
            // followed while it runs. On macOS it arrives as this event and never as an argument.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Opened { urls } = &event {
                for url in urls {
                    commands::mail_links::arrived(app, url.as_str());
                }
                bootstrap::window::bring_forward(app);
            }

            if is_the_end(&event) {
                keep_what_is_being_written(app);
                bootstrap::window::flush(app);
                // After what somebody typed and where the window was, which cost more to lose than a
                // notice left behind.
                infrastructure::desktop::notification::take_away_what_was_shown();
                infrastructure::journal::flush();
            }
        });
}

/// Whether `event` is the application ending, when what was being written is written down and the
/// rest of this run flushed. `Exit` is the one every way out the application is told of ends in,
/// and on macOS the only one Cmd+Q sends.
fn is_the_end(event: &RunEvent) -> bool {
    matches!(event, RunEvent::ExitRequested { .. } | RunEvent::Exit)
}

/// Writes down the newest note of the message being written, once, as the application ends.
///
/// On the thread that is ending, because nothing else is left to do it: a write handed to another
/// thread would be dropped when the process exits. The profile is asked for only when there is a
/// note, and a profile that is not open writes nothing.
fn keep_what_is_being_written(app: &tauri::AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };

    state.being_written.at_the_end(|| {
        state
            .storage
            .profile()
            .ok()
            .map(infrastructure::sqlite::drafts::SqliteDrafts::new)
    });
}

/// How much of this run is written down.
///
/// Asked for from outside the build, in two ways and in this order. `LYONOYL_LOG` is for a terminal
/// and for the machines the platform pass runs on. A file called `detail` in the log folder
/// is for a person who has never opened a terminal — and for the one run where it matters most,
/// the run where the profile will not open and there is no settings screen to reach.
///
/// Anything unreadable is the quiet answer. Every way of being wrong here has to write less down
/// rather than more, because more is a file holding when somebody read their mail.
fn how_much_to_write_down(beside: &std::path::Path) -> ports::journal::Note {
    if let Ok(asked) = std::env::var("LYONOYL_LOG") {
        return ports::journal::Note::parse(&asked);
    }

    match beside
        .join(infrastructure::journal::files::DIRECTORY)
        .join("detail")
        .exists()
    {
        true => ports::journal::Note::Detail,
        false => ports::journal::Note::Worth,
    }
}

/// That nothing anybody wrote can be talked into writing down a password.
///
/// Twenty-five crates in this graph carry `log`, and the HTTP stack carries `tracing`. Two of those
/// call sites are not noise: `async-imap` writes the request line it is about to send, which is
/// `LOGIN` with the password on it, and the raw response, which is the message. The HTTP client
/// Tauri brings writes the host of every connection it opens; nothing here calls it, and it is
/// compiled in either way. With no receiver none of that reaches anywhere — and a receiver is one
/// line in anybody's `main`, or one `tracing_subscriber::fmt().try_init()` inside a dependency.
///
/// Both crates compile a level check into every call site against a constant their Cargo features
/// set. With the constant off the macro expands to nothing: the arguments are never formatted and
/// no receiver, environment variable or thread-local dispatcher can bring them back. These are
/// what fails if the features are ever dropped from `Cargo.toml`.
#[cfg(test)]
mod tests {
    #[test]
    fn nothing_in_this_binary_can_be_made_to_write_down_what_it_sends() {
        assert_eq!(
            log::STATIC_MAX_LEVEL,
            log::LevelFilter::Off,
            "`log` records are compiled in again -- async-imap writes LOGIN and the password on it"
        );
        assert_eq!(
            tracing::level_filters::STATIC_MAX_LEVEL,
            tracing::level_filters::LevelFilter::OFF,
            "`tracing` records are compiled in again -- the HTTP stack writes the host it dials"
        );
    }
}

/// What ends the application, and with it writes down what was being written.
#[cfg(test)]
mod the_end {
    use super::{is_the_end, RunEvent};

    #[test]
    fn ending_is_exit_and_nothing_short_of_it() {
        // `ExitRequested` carries a handle only tauri can make, so only `Exit` is asked about
        // here: it follows `ExitRequested` whenever nothing holds the end off, and nothing in this
        // application does.
        assert!(is_the_end(&RunEvent::Exit));
        assert!(!is_the_end(&RunEvent::Ready));
        assert!(!is_the_end(&RunEvent::Resumed));
    }
}
