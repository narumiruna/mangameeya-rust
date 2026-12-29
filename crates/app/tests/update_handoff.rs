//! Isolated GPUI host experiment, not ReaderView shutdown, an SDK or an installer.
//! The test peer receives requests and can delay, duplicate or lose each callback.

extern crate gpui_kit as gpui;

use gpui::{
    AnyWindowHandle, FutureExt, PromptLevel, Task, TestAppContext, TestSupportExt,
    VisualTestContext, Window, base::async_util::unbounded, component::button::Button, div,
    prelude::*, test::TestWindowExt,
};
use mangameeya_rust::{book::Book, reader::Reader, settings::AppSettings};
use std::{
    fs,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    time::Duration,
};
use tempfile::TempDir;

const DEADLINE: Duration = Duration::from_secs(5);
const WRITE_DELAY: Duration = Duration::from_millis(50);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Request {
    Prepare,
    Cancel,
    Commit,
}

// A worker gets a one-shot reply port, never an entity or a window. Each new
// request has its own port, so a late reply cannot satisfy another request.
type Reply = Arc<dyn Fn() -> bool + Send + Sync>;
struct Peer(SyncSender<(Request, Reply)>);

impl Peer {
    fn send(&self, request: Request) -> impl Future<Output = bool> + use<> {
        // GPUI Kit re-exports only unbounded channels. Admit at most one item.
        let (sender, receiver) = unbounded();
        let used = AtomicBool::new(false);
        let reply =
            Arc::new(move || !used.swap(true, Ordering::Relaxed) && sender.try_send(()).is_ok());
        // A full or disconnected mailbox drops the callback and fails closed.
        _ = self.0.try_send((request, reply));
        async move { receiver.recv().await.is_ok() }
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Phase {
    Reading,
    Offer,
    Preparing,
    Barrier,
    Disarming,
    Committed,
    Unknown,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Write {
    Export,
    Settings,
}

struct Host {
    reader: Reader,
    settings: PathBuf,
    peer: Peer,
    phase: Phase,
    // Replacing this task revokes the previous prompt, callback or deadline.
    wait: Option<Task<()>>,
    writing: Option<Write>,
    closing: bool,
    error: Option<String>,
}

impl Host {
    fn new(
        reader: Reader,
        settings: PathBuf,
        peer: Peer,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let weak = cx.weak_entity();
        // Unlike on_app_quit, this handler can defer close for asynchronous cleanup.
        window.on_window_should_close(cx, move |window, cx| {
            weak.update(cx, |host, cx| {
                host.closing = true;
                host.cancel(window, cx);
                host.phase == Phase::Reading && host.writing.is_none()
            })
            .unwrap_or(true)
        });
        Self {
            reader,
            settings,
            peer,
            phase: Phase::Reading,
            wait: None,
            writing: None,
            closing: false,
            error: None,
        }
    }

    fn reading(&self) -> bool {
        self.phase == Phase::Reading && self.writing != Some(Write::Settings) && !self.closing
    }

    fn cancellable(&self) -> bool {
        matches!(self.phase, Phase::Preparing | Phase::Barrier)
    }

    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.phase == Phase::Offer {
            self.wait = None;
            self.phase = Phase::Reading;
        } else if self.cancellable() {
            self.request(Request::Cancel, window, cx);
        }
    }

    fn prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let install = self.phase == Phase::Preparing;
        let buttons = if install {
            ["Install and restart", "Cancel"]
        } else {
            ["Download", "Later"]
        };
        let answer = window.prompt(PromptLevel::Info, buttons[0], None, &buttons, cx);
        self.wait = Some(cx.spawn_in(window, async move |host, cx| {
            let accepted = matches!(answer.await, Ok(0));
            _ = host.update_in(cx, |host, window, cx| {
                if !accepted {
                    host.cancel(window, cx);
                } else if install {
                    host.phase = Phase::Barrier;
                    host.wait = Some(cx.spawn_in(window, async |host, cx| {
                        cx.background_executor().timer(DEADLINE).await;
                        _ = host.update_in(cx, Host::cancel);
                    }));
                    host.advance(window, cx);
                } else {
                    host.request(Request::Prepare, window, cx);
                }
            });
        }));
    }

    fn request(&mut self, request: Request, window: &mut Window, cx: &mut Context<Self>) {
        self.phase = match request {
            Request::Prepare => Phase::Preparing,
            Request::Cancel => Phase::Disarming,
            Request::Commit => Phase::Committed,
        };
        cx.notify();
        let reply = self
            .peer
            .send(request)
            .with_timeout(DEADLINE, cx.background_executor());
        self.wait = Some(cx.spawn_in(window, async move |host, cx| {
            let ack = matches!(reply.await, Ok(true));
            _ = host.update_in(cx, |host, window, cx| match (request, ack) {
                (Request::Prepare, true) => host.prompt(window, cx),
                (Request::Prepare, false) => host.request(Request::Cancel, window, cx),
                (Request::Cancel, true) => {
                    host.phase = Phase::Reading;
                    host.advance(window, cx);
                }
                (Request::Commit, true) => window.remove_window(),
                (_, false) => {
                    host.phase = Phase::Unknown;
                    host.error = Some(format!("{request:?} not acknowledged"));
                    cx.notify();
                }
            });
        }));
    }

    fn advance(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        if self.writing.is_none() {
            if self.closing && self.phase == Phase::Reading {
                window.remove_window();
            } else if self.phase == Phase::Barrier {
                self.write(Write::Settings, window, cx);
            }
        }
    }

    // Keep the writer alive across cancellation. Only its foreground completion
    // can authorize COMMIT, and a retry cannot overlap the final save.
    fn write(&mut self, file: Write, window: &mut Window, cx: &mut Context<Self>) {
        self.writing = Some(file);
        let delay = cx.background_executor().timer(WRITE_DELAY);
        let task = match file {
            Write::Export => {
                let book = self.reader.book.clone().unwrap();
                let page = self.reader.current;
                let path = cx.prompt_for_new_path(&book.path, self.reader.current_name());
                cx.background_spawn(async move {
                    match path.await {
                        Ok(Ok(Some(path))) => {
                            delay.await;
                            book.save_page(page, &path)
                        }
                        Ok(Ok(None)) => Ok(()),
                        _ => Err("Export dialog failed".into()),
                    }
                })
            }
            Write::Settings => {
                let snapshot = self.reader.settings.clone();
                let path = self.settings.clone();
                cx.background_spawn(async move {
                    delay.await;
                    snapshot.save_to(&path)
                })
            }
        };
        cx.spawn_in(window, async move |host, cx| {
            let result = task.await;
            _ = host.update_in(cx, |host, window, cx| {
                host.writing = None;
                if let Err(error) = result {
                    host.error = Some(error);
                    host.closing = false;
                    host.cancel(window, cx);
                } else if file == Write::Settings && host.phase == Phase::Barrier {
                    host.request(Request::Commit, window, cx);
                }
                host.advance(window, cx);
            });
        })
        .detach();
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        // Unexpected view loss or app shutdown: no veto and no implied ACK.
        if self.cancellable() {
            drop(self.peer.send(Request::Cancel));
        }
    }
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = self.reader.current_name().unwrap().to_owned();
        let next = cx.listener(|host, _, _, cx| {
            if host.reading() {
                host.reader.next();
                cx.notify();
            }
        });
        let export = cx.listener(|host, _, w, cx| {
            if host.reading() && host.writing.is_none() {
                host.write(Write::Export, w, cx);
            }
        });
        let update = cx.listener(|host, _, w, cx| {
            if host.reading() {
                host.phase = Phase::Offer;
                host.prompt(w, cx);
            }
        });
        div()
            .flex()
            .child(Button::new("next").label(page).on_click(next))
            .child(Button::new("export").label("Export").on_click(export))
            .child(Button::new("update").label("Update").on_click(update))
            .when(self.cancellable(), |row| {
                let cancel = cx.listener(|host, _, w, cx| host.cancel(w, cx));
                row.child(Button::new("cancel").label("Cancel").on_click(cancel))
            })
            .when_some(self.error.clone(), |row, error| {
                row.child(
                    div()
                        .id("error")
                        .test_support()
                        .aria_label(error.clone())
                        .child(error),
                )
            })
    }
}

struct Fixture {
    dir: TempDir,
    window: AnyWindowHandle,
    requests: Receiver<(Request, Reply)>,
}

impl Fixture {
    fn new(cx: &mut TestAppContext) -> Self {
        let dir = tempfile::tempdir().unwrap();
        for i in 1..=3 {
            image::RgbaImage::from_pixel(2, 2, image::Rgba([0, i, 0, 255]))
                .save(dir.path().join(format!("{i}.png")))
                .unwrap();
        }
        let mut reader = Reader::default();
        reader.set_book(Arc::new(Book::open(dir.path(), false).unwrap()), None);
        let (tx, requests) = mpsc::sync_channel(4);
        cx.update(gpui::init);
        let path = dir.path().join("settings.json");
        let window = cx
            .add_window(|window, cx| Host::new(reader, path, Peer(tx), window, cx))
            .into();
        cx.run_until_parked();
        Self {
            dir,
            window,
            requests,
        }
    }

    fn click(&self, id: &'static str, cx: &mut TestAppContext) {
        cx.update_window(self.window, |_, window, cx| window.click(id, cx))
            .unwrap();
        cx.run_until_parked();
    }

    fn expect(&self, request: Request) -> Reply {
        let (actual, reply) = self.requests.try_recv().unwrap();
        assert_eq!(actual, request);
        reply
    }

    fn quiet(&self) {
        assert!(
            self.requests.try_recv().is_err(),
            "unexpected handoff request"
        );
    }

    fn prepare(&self, cx: &mut TestAppContext) -> Reply {
        self.click("update", cx);
        self.click("update", cx);
        assert_eq!(cx.pending_prompt().unwrap().0, "Download");
        self.quiet();
        answer("Download", cx);
        assert!(!cx.has_pending_prompt());
        self.expect(Request::Prepare)
    }

    fn approve(&self, cx: &mut TestAppContext) {
        acknowledge(self.prepare(cx), cx);
        assert_eq!(cx.pending_prompt().unwrap().0, "Install and restart");
        self.quiet();
        answer("Install and restart", cx);
    }
}

fn acknowledge(reply: Reply, cx: &TestAppContext) {
    cx.background_spawn(async move {
        assert!(reply());
        assert!(!reply(), "duplicate callback accepted");
    })
    .detach();
    cx.run_until_parked();
}

fn answer(button: &str, cx: &TestAppContext) {
    cx.simulate_prompt_answer(button);
    cx.run_until_parked();
}

fn advance(by: Duration, cx: &TestAppContext) {
    cx.executor().advance_clock(by);
    cx.run_until_parked();
}

#[gpui::test]
fn commit_waits_for_the_export_and_final_snapshot(cx: &mut TestAppContext) {
    let f = Fixture::new(cx);
    let path = f.dir.path().join("settings.json");
    let export = f.dir.path().join("copy.png");
    f.click("export", cx);
    cx.simulate_new_path_selection(|_| Some(export.clone()));
    f.click("next", cx); // Page 1 is exporting; page 2 is now current.
    f.approve(cx);
    f.click("next", cx); // The barrier must keep page 2 in the final snapshot.
    assert!(!export.exists());
    f.quiet();
    advance(WRITE_DELAY, cx);
    assert!(!path.exists());
    f.click("export", cx);
    assert!(!cx.did_prompt_for_new_path());
    assert_eq!(
        fs::read(export).unwrap(),
        fs::read(f.dir.path().join("1.png")).unwrap()
    );
    f.quiet();
    advance(WRITE_DELAY, cx);
    let snapshot = AppSettings::load_from(&path).unwrap();
    assert_eq!(snapshot.positions[&snapshot.recent[0]], 1);
    acknowledge(f.expect(Request::Commit), cx);
    assert!(cx.windows().is_empty());
    f.quiet();
}

#[gpui::test]
fn corrupt_settings_veto_exit_and_allow_reading_after_disarm(cx: &mut TestAppContext) {
    let f = Fixture::new(cx);
    let path = f.dir.path().join("settings.json");
    fs::write(&path, b"{").unwrap();
    f.approve(cx);
    advance(WRITE_DELAY, cx);
    let cancel = f.expect(Request::Cancel);
    assert_eq!(fs::read(path).unwrap(), b"{");
    f.click("update", cx);
    assert!(!cx.has_pending_prompt());
    acknowledge(cancel, cx);
    f.click("next", cx);
    cx.update_window(f.window, |_, w, _| {
        assert!(w.find("error").label().unwrap().contains("settings.json"));
        assert_eq!(w.find("next").label(), Some("2.png"));
    })
    .unwrap();
    f.quiet();
}

#[gpui::test]
fn postponement_and_cancel_before_and_during_the_write(cx: &mut TestAppContext) {
    let f = Fixture::new(cx);
    f.click("update", cx);
    answer("Later", cx);
    f.quiet();
    acknowledge(f.prepare(cx), cx);
    answer("Cancel", cx);
    acknowledge(f.expect(Request::Cancel), cx);
    f.approve(cx);
    f.click("cancel", cx);
    acknowledge(f.expect(Request::Cancel), cx);
    f.click("update", cx);
    assert!(
        !cx.has_pending_prompt(),
        "the old writer still owns the snapshot"
    );
    advance(WRITE_DELAY, cx);
    assert!(f.dir.path().join("settings.json").is_file());
    f.quiet();
}

#[gpui::test]
fn failed_export_revokes_a_pending_prompt(cx: &mut TestAppContext) {
    let f = Fixture::new(cx);
    let source = f.dir.path().join("1.png");
    let bytes = fs::read(&source).unwrap();
    for prompt in ["Download", "Install and restart"] {
        f.click("export", cx);
        // Book::save_page rejects attempts to overwrite the original image.
        cx.simulate_new_path_selection(|_| Some(source.clone()));
        f.click("update", cx);
        if prompt == "Install and restart" {
            answer("Download", cx);
            acknowledge(f.expect(Request::Prepare), cx);
        }
        assert_eq!(cx.pending_prompt().unwrap().0, prompt);
        advance(WRITE_DELAY, cx);
        if prompt == "Install and restart" {
            acknowledge(f.expect(Request::Cancel), cx);
        }
        answer(prompt, cx);
        advance(WRITE_DELAY, cx);
        f.quiet();
        assert_eq!(fs::read(&source).unwrap(), bytes);
        assert!(!f.dir.path().join("settings.json").exists());
    }
}

#[gpui::test]
fn close_during_save_waits_for_disarm_even_after_the_write_finishes(cx: &mut TestAppContext) {
    let f = Fixture::new(cx);
    f.approve(cx);
    assert!(!VisualTestContext::from_window(f.window, cx).simulate_close());
    let cancel = f.expect(Request::Cancel);
    advance(WRITE_DELAY, cx);
    assert!(f.dir.path().join("settings.json").is_file());
    assert_eq!(cx.windows(), [f.window]);
    f.quiet();
    acknowledge(cancel, cx);
    assert!(cx.windows().is_empty());
    f.quiet();
}

#[gpui::test]
fn close_is_vetoed_until_disarm_and_export_complete(cx: &mut TestAppContext) {
    let f = Fixture::new(cx);
    f.click("export", cx);
    f.approve(cx);
    assert!(!VisualTestContext::from_window(f.window, cx).simulate_close());
    acknowledge(f.expect(Request::Cancel), cx);
    assert_eq!(cx.windows(), [f.window]);
    let output = f.dir.path().join("export.png");
    cx.simulate_new_path_selection(|_| Some(output.clone()));
    advance(WRITE_DELAY, cx);
    assert!(output.is_file());
    assert!(cx.windows().is_empty());
    f.quiet();
}

#[gpui::test]
fn ordinary_app_quit_never_commits_a_prepared_update(cx: &mut TestAppContext) {
    let f = Fixture::new(cx);
    acknowledge(f.prepare(cx), cx);
    cx.quit();
    answer("Install and restart", cx);
    advance(DEADLINE, cx);
    assert!(!f.expect(Request::Cancel)());
    f.quiet();
}

#[gpui::test]
fn dropped_window_cannot_commit_a_late_save(cx: &mut TestAppContext) {
    let f = Fixture::new(cx);
    f.approve(cx);
    cx.update_window(f.window, |_, w, _| w.remove_window())
        .unwrap();
    advance(WRITE_DELAY, cx);
    assert!(f.dir.path().join("settings.json").is_file());
    assert!(!f.expect(Request::Cancel)());
    f.quiet();
}

#[gpui::test]
fn expired_ready_callback_cannot_approve_a_retry(cx: &mut TestAppContext) {
    let f = Fixture::new(cx);
    let expired = f.prepare(cx);
    advance(DEADLINE, cx);
    acknowledge(f.expect(Request::Cancel), cx);
    let current = f.prepare(cx);
    assert!(!expired());
    cx.run_until_parked();
    assert!(!cx.has_pending_prompt());
    assert!(current()); // Already queued, but not yet delivered on the UI thread.
    f.click("cancel", cx);
    acknowledge(f.expect(Request::Cancel), cx);
    assert!(!cx.has_pending_prompt());
    f.quiet();
}

#[gpui::test]
fn stalled_export_and_missing_cancel_ack_do_not_allow_a_retry(cx: &mut TestAppContext) {
    let f = Fixture::new(cx);
    f.click("export", cx);
    f.approve(cx);
    advance(DEADLINE, cx);
    let lost = f.expect(Request::Cancel);
    advance(DEADLINE, cx);
    assert!(!lost());
    cx.simulate_new_path_selection(|_| Some(f.dir.path().join("late.png")));
    cx.run_until_parked();
    assert!(f.dir.path().join("late.png").is_file());
    f.click("update", cx);
    assert!(!cx.has_pending_prompt());
    assert!(!f.dir.path().join("settings.json").exists());
    f.quiet();
}

#[gpui::test]
fn lost_commit_ack_is_neither_cancel_nor_permission_to_retry(cx: &mut TestAppContext) {
    let f = Fixture::new(cx);
    f.approve(cx);
    advance(WRITE_DELAY, cx);
    let lost = f.expect(Request::Commit);
    advance(DEADLINE, cx);
    f.click("update", cx);
    assert!(!lost());
    assert!(!cx.has_pending_prompt());
    cx.update_window(f.window, |_, w, _| {
        assert_eq!(w.find("error").label(), Some("Commit not acknowledged"));
        assert!(w.try_find("cancel").is_none());
    })
    .unwrap();
    cx.quit();
    f.quiet();
}
