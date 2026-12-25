use super::oel::Panel;
use super::press::{
    HOLD, Press, blue_button, button_name, chrome_button, key_button, name_button, philips_button, silver_button,
    sony_button,
};
use super::{Chrome, DOTS, Dial, Meter, Pose, Silver, Step, meter_commands, steps, text_commands, wide_text_commands};
use crate::audio::Engine;
use crate::core::{Button, Command, Display, Input, Repeat, Source, Tape};
use crate::disc;
use crate::library::watch;
use crate::oel::WIDTH;
use crate::publish::{Publisher, Request, is_first};
use crate::runtime::{Effect, Message, Runtime};
use crate::state::{Model, View};
use crate::{spotify, state};
use chrono::Timelike;
use slint::winit_030::{EventResult, WinitWindowAccessor, winit};
use slint::{ComponentHandle, ModelRc, Timer, TimerMode, VecModel};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

slint::include_modules!();

const TICK: Duration = Duration::from_millis(50);
const FRAME: Duration = Duration::from_millis(33);
/// The blue display's own pace, which is that of its clips.
const SLOW_FRAME: Duration = Duration::from_millis(55);
/// A volume key held down waits this many beats, then turns the volume at each one.
const BEAT: Duration = Duration::from_millis(100);
const BEATS: u32 = 4;
/// From day to night, or back.
const SUNSET: Duration = Duration::from_millis(4200);
/// A disc's way in or out, with the faceplate folding for it.
const DISC: Duration = Duration::from_millis(3400);
const TAPE: Duration = Duration::from_millis(800);
/// How long the last save may take before the window closes anyway.
const PATIENCE: Duration = Duration::from_secs(2);
/// The faceplates to choose from, in the order they are listed.
const MODELS: [Model; 7] =
    [Model::Deh09bt, Model::DehP7600mp, Model::Dfx888, Model::CqDf801u, Model::Dc480, Model::CdxG1200u, Model::None];

/// Width over height.
fn aspect(view: View, model: Model) -> f32 {
    match (view, model) {
        (View::Radio, Model::DehP7600mp) => 1848.0 / 594.0,
        (View::Radio, Model::Dfx888) => 1848.0 / 560.0,
        (View::Radio, Model::CqDf801u | Model::Dc480) => 1848.0 / 562.0,
        (View::Radio, Model::CdxG1200u) => 1848.0 / 570.0,
        (View::Radio, _) => 1400.0 / 431.0,
        (View::Dashboard, _) => 1400.0 / 1810.0,
    }
}

/// The window's shape: which view and faceplate it has, and how wide each one was left.
#[derive(Default)]
struct Shape {
    view: Cell<View>,
    model: Cell<Model>,
    radio: Cell<Option<f32>>,
    dashboard: Cell<Option<f32>>,
    settled: Cell<Option<(f32, f32)>>,
}

impl Shape {
    /// Everything that depends on the faceplate, but not whether it is in.
    fn set_model(&self, app: &App, model: Model) {
        self.model.set(model);
        app.set_model(face_number(model));
        help(app, model);
    }

    fn is_blue(&self) -> bool {
        self.model.get() == Model::DehP7600mp
    }

    fn is_silver(&self) -> bool {
        self.model.get() == Model::Dfx888
    }

    fn is_chrome(&self) -> bool {
        self.model.get() == Model::CqDf801u
    }

    fn is_philips(&self) -> bool {
        self.model.get() == Model::Dc480
    }

    fn is_sony(&self) -> bool {
        self.model.get() == Model::CdxG1200u
    }

    fn width(&self) -> &Cell<Option<f32>> {
        match self.view.get() {
            View::Radio => &self.radio,
            View::Dashboard => &self.dashboard,
        }
    }

    fn set_view(&self, app: &App, view: View) {
        self.view.set(view);
        app.set_dashboard(view == View::Dashboard);
        let screen = screen_height(app);
        let aspect = aspect(view, self.model.get());
        let width = self.width().get().unwrap_or(match view {
            View::Radio => 1000.0,
            View::Dashboard => screen.map_or(980.0, |h| h * 0.88) * aspect,
        });
        // A width kept from a larger screen must not hide half the dashboard.
        let width = screen.map_or(width, |h| width.min(h * 0.97 * aspect));
        let size = (width, width / aspect);
        self.settled.set(Some(size));
        let window = app.window();
        // On Wayland a window grows downwards, off the screen, and may not move itself.
        // Shown anew, it is placed whole.
        let anew = window.is_visible() && view == View::Dashboard && std::env::var_os("WAYLAND_DISPLAY").is_some();
        if anew {
            let _ = window.hide();
        }
        window.set_size(slint::LogicalSize::new(size.0, size.1));
        if anew && let Err(e) = window.show() {
            eprintln!("cannot show the dashboard: {e}");
            let _ = slint::quit_event_loop();
        }
    }
}

/// What the interface calls a faceplate.
fn face_number(model: Model) -> i32 {
    match model {
        Model::DehP7600mp => 1,
        Model::Dfx888 => 2,
        Model::CqDf801u => 3,
        Model::Dc480 => 4,
        Model::CdxG1200u => 5,
        Model::Deh09bt | Model::None => 0,
    }
}

fn screen_height(app: &App) -> Option<f32> {
    let monitor = app.window().with_winit_window(|w| w.current_monitor())??;
    Some(monitor.size().height as f32 / app.window().scale_factor())
}

/// To the front, wherever it was.
fn raise(app: &App) {
    let window = app.window();
    window.set_minimized(false);
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        // A window may not raise itself there, but a new one comes up on top.
        let _ = window.hide();
        if let Err(e) = window.show() {
            eprintln!("cannot show the window: {e}");
            let _ = slint::quit_event_loop();
        }
    } else {
        window.with_winit_window(|w| w.focus_window());
    }
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let bus = zbus::blocking::Connection::session().inspect_err(|e| eprintln!("no session bus: {e}")).ok();
    if bus.as_ref().is_some_and(|bus| !is_first(bus)) {
        return Ok(());
    }
    slint::BackendSelector::new().backend_name("winit".into()).select()?;
    slint::set_xdg_app_id("onedin")?;
    let app = App::new()?;
    let state_path = state::default_path();
    let first_time = !state_path.exists();
    let stored = state::load(&state_path);
    let shape = Rc::new(Shape::default());
    shape.radio.set(stored.width);
    shape.dashboard.set(stored.dashboard_width);
    shape.set_model(&app, stored.model);
    shape.set_view(&app, stored.view);
    app.set_fitted(stored.model != Model::None);
    app.set_night(stored.night);
    app.set_help(first_time);

    let (tx, rx) = channel::<Message>();
    let audio_tx = tx.clone();
    let engine = Arc::new(Engine::new(move |n, e| drop(audio_tx.send(Message::Audio(n, e)))));
    let shown = Arc::new(Mutex::new(None::<Display>));

    let worker = {
        let (engine, tx, weak, shown) = (engine.clone(), tx.clone(), app.as_weak(), shown.clone());
        std::thread::Builder::new().name("radio".into()).spawn(move || {
            let mut runtime = connect(engine, tx, weak.clone(), state_path, bus);
            runtime.start();
            let mut last = Instant::now();
            let mut previous = None;
            loop {
                match rx.recv_timeout(TICK.saturating_sub(last.elapsed())) {
                    Ok(message) => runtime.handle(message),
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
                if last.elapsed() >= TICK {
                    let now = chrono::Local::now();
                    let clock = Input::Clock { hour: now.hour() as u8, minute: now.minute() as u8 };
                    runtime.handle(Message::Input(clock));
                    runtime.handle(Message::Input(Input::Tick(last.elapsed())));
                    last = Instant::now();
                }
                let display = runtime.display();
                if previous.as_ref() != Some(&display) {
                    *shown.lock().expect("no panics while holding it") = Some(display.clone());
                    let (next, shown) = (display.clone(), shown.clone());
                    // Fails only when the window is already gone.
                    let _ = weak.upgrade_in_event_loop(move |app| {
                        show(&app, &next);
                        tape(&app, &next, &shown);
                    });
                    previous = Some(display);
                }
            }
        })?
    };

    let panel = Rc::new(RefCell::new(Panel::new(stored.layout, stored.clip.as_deref())));
    let silver = Rc::new(RefCell::new(Silver::new(stored.pattern)));
    let chrome = Rc::new(RefCell::new(Chrome::new(stored.scene)));
    let screens = Screens { panel, silver, chrome };
    let release = gestures(&app, &tx, &shown, &shape, &screens);
    faces(&app, &tx, engine.clone(), &shape);
    let _meter = meter(&app, engine, shown, shape.clone(), screens);
    window_events(&app, &tx, shape, release);
    app.show()?;
    // Changing the view may close the window for a moment; that is not the end.
    slint::run_event_loop_until_quit()?;
    drop(app);
    drop(tx);
    // The worker owns the last state; it has saved before asking to quit.
    drop(worker);
    Ok(())
}

/// Wires the runtime to the outside world.
fn connect(
    engine: Arc<Engine>,
    tx: Sender<Message>,
    weak: slint::Weak<App>,
    state_path: PathBuf,
    bus: Option<zbus::blocking::Connection>,
) -> Runtime<Arc<Engine>> {
    let spotify = match &bus {
        Some(bus) => {
            let tx = tx.clone();
            spotify::start(bus.clone(), spotify::Config::default(), move |e| drop(tx.send(Message::Spotify(e))))
        }
        // Orders go nowhere; everything else still works.
        None => channel().0,
    };
    let publisher = bus.and_then(|bus| {
        let tx = Mutex::new(tx.clone());
        let send = move |r: Request| drop(tx.lock().expect("no panics while holding it").send(Message::Desktop(r)));
        let covers = state::base("XDG_CACHE_HOME", ".cache").join("onedin");
        Publisher::new(bus, covers, send).inspect_err(|e| eprintln!("media controls: {e}")).ok()
    });
    let clipboard = || arboard::Clipboard::new().and_then(|mut c| c.get_text()).ok();
    let watcher = Mutex::new(None);
    let drive = {
        let tx = tx.clone();
        disc::watch(move |d| drop(tx.send(Message::Drive(d))))
    };
    let effect = move |effect| match effect {
        Effect::Quit => {
            let _ = weak.upgrade_in_event_loop(|_| drop(slint::quit_event_loop()));
        }
        Effect::Raise => {
            let _ = weak.upgrade_in_event_loop(|app| raise(&app));
        }
        Effect::Eject => drive.eject(),
        Effect::PickFolder => {
            let tx = tx.clone();
            std::thread::spawn(move || {
                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                    let _ = tx.send(Message::FolderPicked(folder));
                }
            });
        }
        Effect::Scan(folder) => {
            *watcher.lock().expect("no panics while holding it") = Some({
                let tx = tx.clone();
                watch(folder.clone(), move |library| drop(tx.send(Message::Scanned(folder.clone(), library))))
            });
        }
    };
    Runtime::new(engine, spotify, publisher, clipboard, effect, state_path)
}

fn show(app: &App, display: &Display) {
    let (lit, unlit) = text_commands(&display.text);
    app.set_lit_segments(lit.into());
    app.set_unlit_segments(unlit.into());
    let (lit, unlit) = wide_text_commands(&display.text);
    app.set_wide_lit(lit.into());
    app.set_wide_unlit(unlit.into());
    app.set_light(match (display.on, display.brightness) {
        (false, _) => 0.0,
        (true, 1) => 0.38,
        (true, 2) => 0.66,
        (true, _) => 1.0,
    });
    app.set_badge(display.source.name().into());
    app.set_shuffle(display.shuffle);
    app.set_repeat(display.repeat != Repeat::Off);
    app.set_repeat_one(display.repeat == Repeat::One);
    app.set_playing(display.playing);
    app.set_loud(display.loud);
    app.set_eq(display.eq);
    app.set_mute(display.volume == 0);
    app.set_disc(display.source == Source::Cd);
    if app.get_disc_in() != display.disc.is_some() {
        // One that was there from the start is just there.
        let seen = display.disc != Some(false) && app.get_fitted();
        app.set_disc_travel(if seen { DISC.as_millis() as i64 } else { 0 });
        app.set_disc_in(display.disc.is_some());
    }
    let length = display.length.as_secs_f32();
    app.set_place(if length > 0.0 { display.elapsed.as_secs_f32() / length } else { 0.0 });
    app.set_gains(ModelRc::new(VecModel::from(display.graphic.map(i32::from).to_vec())));
}

/// The cassette radio's tape. Every source is another tape, so one leaves before the next goes in.
fn tape(app: &App, display: &Display, shown: &Arc<Mutex<Option<Display>>>) {
    if app.get_tape_changing() {
        return;
    }
    let source = match display.source {
        Source::Usb => 0,
        Source::Cd => 1,
        Source::Spotify => 2,
    };
    app.set_tape_travel(TAPE.as_millis() as i64);
    if app.get_tape_source() != source && app.get_tape_pose() != 0 {
        app.set_tape_changing(true);
        app.set_tape_pose(0);
        let (weak, shown) = (app.as_weak(), shown.clone());
        Timer::single_shot(TAPE, move || {
            let Some(app) = weak.upgrade() else { return };
            app.set_tape_changing(false);
            // Much may have happened meanwhile.
            let now = shown.lock().expect("no panics while holding it").clone();
            if let Some(display) = now {
                tape(&app, &display, &shown);
            }
        });
        return;
    }
    app.set_tape_source(source);
    app.set_tape_pose(match display.tape {
        Tape::Missing => 0,
        Tape::Out => 1,
        Tape::In => 2,
    });
    // What is written on a label stays there without power.
    if display.on {
        app.set_written(display.written.as_str().into());
        // Nor does it change as the tape leaves.
        if display.tape != Tape::Missing {
            app.set_tape_label(display.written.as_str().into());
        }
    }
}

/// Asks for a clean exit, and makes sure of it.
fn quit(tx: &Sender<Message>) {
    let _ = tx.send(Message::Desktop(Request::Command(Command::Quit)));
    Timer::single_shot(PATIENCE, || drop(slint::quit_event_loop()));
}

/// The displays that are drawn here.
#[derive(Clone)]
struct Screens {
    panel: Rc<RefCell<Panel>>,
    silver: Rc<RefCell<Silver>>,
    chrome: Rc<RefCell<Chrome>>,
}

/// Mouse and keyboard. Returns what to do when the window loses the keyboard.
fn gestures(
    app: &App,
    tx: &Sender<Message>,
    shown: &Arc<Mutex<Option<Display>>>,
    shape: &Rc<Shape>,
    Screens { panel, silver, chrome }: &Screens,
) -> impl Fn() + 'static {
    let press = Rc::new(RefCell::new(Press::default()));
    let dial = Rc::new(RefCell::new(Dial::default()));
    let timer = Rc::new(Timer::default());
    let send = {
        let tx = tx.clone();
        move |input: Input| drop(tx.send(Message::Input(input)))
    };

    let down = {
        let (press, timer, weak, send, shown, shape) =
            (press.clone(), timer.clone(), app.as_weak(), send.clone(), shown.clone(), shape.clone());
        Rc::new(move |key: Button| {
            // Whatever was down before is over, so its hold always ends.
            let before = press.borrow_mut().up();
            if let Some(input) = before {
                send(input);
            }
            let presets = shown.lock().expect("no panics while holding it").as_ref().is_some_and(|d| d.presets);
            let button = match () {
                _ if shape.is_silver() => silver_button(key, presets),
                _ if shape.is_sony() => sony_button(key, presets),
                _ => key,
            };
            press.borrow_mut().down(button);
            weak.unwrap().set_down(button_name(key).into());
            let quiet = shape.model.get() != Model::Deh09bt;
            let (press, send, shown) = (press.clone(), send.clone(), shown.clone());
            timer.start(TimerMode::SingleShot, HOLD, move || {
                let presets = shown.lock().expect("no panics while holding it").as_ref().is_some_and(|d| d.presets);
                let input = press.borrow_mut().held(presets, quiet);
                if let Some(input) = input {
                    send(input);
                }
            });
        })
    };
    let up = {
        let (press, timer, weak, send) = (press.clone(), timer.clone(), app.as_weak(), send.clone());
        Rc::new(move || {
            timer.stop();
            weak.unwrap().set_down("".into());
            let input = press.borrow_mut().up();
            if let Some(input) = input {
                send(input);
            }
        })
    };
    let turn = {
        let (dial, weak, send, shape) = (dial.clone(), app.as_weak(), send.clone(), shape.clone());
        Rc::new(move |steps: i32| {
            if steps != 0 {
                weak.unwrap().set_dial_angle(dial.borrow().angle());
                send(if shape.is_philips() { Input::Knob(steps) } else { Input::Turn(steps) });
            }
        })
    };

    // The display key works on the display alone: short for another clip, held for another layout.
    let since = Rc::new(Cell::new(None::<Instant>));
    let screen = {
        let (panel, tx, shown) = (panel.clone(), tx.clone(), shown.clone());
        Rc::new(move |change: fn(&mut Panel)| {
            let on = shown.lock().expect("no panics while holding it").as_ref().is_some_and(|d| d.on);
            if on {
                let mut panel = panel.borrow_mut();
                change(&mut panel);
                let _ = tx.send(Message::Screen(panel.layout, panel.clip_name().into()));
            }
        })
    };
    // The Panasonics have such a key, too: another way to show the spectrum, or another picture.
    let spectrum = {
        let (silver, chrome, shape) = (silver.clone(), chrome.clone(), shape.clone());
        let (tx, shown) = (tx.clone(), shown.clone());
        Rc::new(move |by: i8| {
            let on = shown.lock().expect("no panics while holding it").as_ref().is_some_and(|d| d.on);
            if on && shape.is_chrome() {
                let mut chrome = chrome.borrow_mut();
                chrome.step(by);
                let _ = tx.send(Message::Scene(chrome.scene()));
            } else if on {
                let mut silver = silver.borrow_mut();
                silver.step(by);
                let _ = tx.send(Message::Pattern(silver.pattern()));
            }
        })
    };
    // Its volume keys go on for as long as they are held.
    let rocker = Rc::new(Timer::default());
    {
        let (down, since, weak) = (down.clone(), since.clone(), app.as_weak());
        let (spectrum, rocker, send) = (spectrum.clone(), rocker.clone(), send.clone());
        app.on_key_down(move |name| {
            if name == "clip" || name == "scene" {
                since.set(Some(Instant::now()));
                weak.unwrap().set_down(name);
            } else if name == "pattern" {
                weak.unwrap().set_down(name);
                spectrum(1);
            } else if name == "louder" || name == "quieter" {
                let steps = if name == "louder" { 1 } else { -1 };
                weak.unwrap().set_down(name);
                send(Input::Turn(steps));
                let (send, beats) = (send.clone(), Cell::new(0));
                rocker.start(TimerMode::Repeated, BEAT, move || {
                    beats.set(beats.get() + 1);
                    if beats.get() > BEATS {
                        send(Input::Turn(steps));
                    }
                });
            } else if name == "release" {
                weak.unwrap().set_down(name);
            } else if let Some(button) = name_button(&name) {
                down(button);
            }
        });
    }
    {
        let (up, since, weak, screen) = (up.clone(), since.clone(), app.as_weak(), screen.clone());
        let (rocker, spectrum, send) = (rocker.clone(), spectrum.clone(), send.clone());
        app.on_key_up(move |name| {
            rocker.stop();
            match since.take() {
                Some(then) if name == "clip" => {
                    weak.unwrap().set_down("".into());
                    screen(if then.elapsed() >= HOLD { |p| p.layout = p.layout.next() } else { |p| p.step(1) });
                }
                // Held, it is the text that changes.
                Some(then) if name == "scene" => {
                    weak.unwrap().set_down("".into());
                    if then.elapsed() >= HOLD { send(Input::Press(Button::Disp)) } else { spectrum(1) }
                }
                // The front comes off: another radio may go in.
                _ if name == "release" => {
                    up();
                    weak.unwrap().invoke_typed("r".into(), false, false);
                }
                _ => up(),
            }
        });
    }
    {
        let dial = dial.clone();
        app.on_dial_down(move |x, y| dial.borrow_mut().down(x, y));
    }
    {
        let (dial, turn) = (dial.clone(), turn.clone());
        app.on_dial_moved(move |x, y| {
            let steps = dial.borrow_mut().moved(x, y);
            turn(steps);
        });
    }
    {
        let (dial, send, shape) = (dial.clone(), send.clone(), shape.clone());
        app.on_dial_up(move || {
            if dial.borrow_mut().up() {
                send(Input::Press(if shape.is_blue() || shape.is_philips() { Button::Pause } else { Button::Dial }));
            }
        });
    }
    {
        let (dial, turn) = (dial.clone(), turn.clone());
        let rest = Cell::new(0.0);
        app.on_wheel(move |delta| {
            let steps = notches(&rest, delta);
            dial.borrow_mut().turn(steps);
            turn(steps);
        });
    }
    // The cassette radio's second knob; pressed, it is a key.
    let tuner = Rc::new(RefCell::new(Dial::default()));
    let tune = {
        let (tuner, weak, send) = (tuner.clone(), app.as_weak(), send.clone());
        Rc::new(move |steps: i32| {
            if steps != 0 {
                weak.unwrap().set_tune_angle(tuner.borrow().angle());
                send(Input::Tune(steps));
            }
        })
    };
    {
        let (tuner, down) = (tuner.clone(), down.clone());
        app.on_tune_down(move |x, y| {
            tuner.borrow_mut().down(x, y);
            down(Button::Enter);
        });
    }
    {
        let (tuner, tune) = (tuner.clone(), tune.clone());
        let (press, timer, send) = (press.clone(), timer.clone(), send.clone());
        app.on_tune_moved(move |x, y| {
            let steps = tuner.borrow_mut().moved(x, y);
            if steps != 0 {
                timer.stop();
                let input = press.borrow_mut().cancel();
                if let Some(input) = input {
                    send(input);
                }
            }
            tune(steps);
        });
    }
    {
        let (tuner, up) = (tuner.clone(), up.clone());
        app.on_tune_up(move || {
            tuner.borrow_mut().up();
            up();
        });
    }
    {
        let rest = Cell::new(0.0);
        app.on_tune_wheel(move |delta| {
            let steps = notches(&rest, delta);
            tuner.borrow_mut().turn(steps);
            tune(steps);
        });
    }
    {
        let send = send.clone();
        app.on_slide(move |n, gain| send(Input::Slider(n as usize, gain as i8)));
    }
    {
        let (weak, down, tx, shape) = (app.as_weak(), down, tx.clone(), shape.clone());
        app.on_typed(move |text, repeat, control| {
            let app = weak.unwrap();
            let is = |k: slint::platform::Key| text.starts_with(char::from(k));
            if is(slint::platform::Key::F1) {
                app.set_help(!repeat ^ app.get_help());
                return true;
            }
            if app.get_help() && !repeat {
                app.set_help(false);
                if is(slint::platform::Key::Escape) {
                    return true;
                }
            }
            if control {
                let wanted = text.eq_ignore_ascii_case("q") || text.as_str() == "\u{11}";
                if wanted {
                    quit(&tx);
                }
                return wanted;
            }
            if app.get_picker() {
                let last = MODELS.len() as i32 - 1;
                match () {
                    _ if is(slint::platform::Key::UpArrow) => app.set_picked((app.get_picked() - 1).max(0)),
                    _ if is(slint::platform::Key::DownArrow) => app.set_picked((app.get_picked() + 1).min(last)),
                    _ if is(slint::platform::Key::Return) && !repeat => app.invoke_choose(app.get_picked()),
                    _ if !repeat => app.set_picker(false),
                    _ => {}
                }
                return true;
            }
            let view = text.eq_ignore_ascii_case("v");
            if view || text.eq_ignore_ascii_case("r") {
                let turn = |view| {
                    shape.set_view(&app, view);
                    let _ = tx.send(Message::View(view));
                };
                match shape.view.get() {
                    // A faceplate in the air belongs to the dashboard.
                    _ if repeat || app.get_loose() => {}
                    View::Dashboard if view && app.get_fitted() => turn(View::Radio),
                    // There is no radio to show alone: offer one.
                    View::Dashboard => app.invoke_pick(),
                    View::Radio => {
                        turn(View::Dashboard);
                        if !view {
                            app.invoke_pick();
                        }
                    }
                }
                return true;
            }
            if text.eq_ignore_ascii_case("n") {
                if !repeat && shape.view.get() == View::Dashboard {
                    app.invoke_turn_hour();
                }
                return true;
            }
            for (key, steps) in [(slint::platform::Key::UpArrow, 1), (slint::platform::Key::DownArrow, -1)] {
                if is(key) {
                    dial.borrow_mut().turn(steps);
                    turn(steps);
                    return true;
                }
            }
            if text.eq_ignore_ascii_case("p") {
                if !repeat {
                    let _ = tx.send(Message::Input(Input::Power));
                }
                return true;
            }
            if shape.is_blue() && text.eq_ignore_ascii_case("c") {
                if text.as_str() == "c" {
                    screen(|p| p.step(1))
                } else {
                    screen(|p| p.step(-1))
                }
                return true;
            }
            if shape.is_blue() && text.eq_ignore_ascii_case("l") {
                if !repeat {
                    screen(|p| p.layout = p.layout.next());
                }
                return true;
            }
            if (shape.is_silver() || shape.is_chrome()) && text.eq_ignore_ascii_case("c") {
                spectrum(if text.as_str() == "c" { 1 } else { -1 });
                return true;
            }
            let button = match key_button(&text) {
                Some(_) if shape.model.get() != Model::Deh09bt && text.as_str() == " " => Some(Button::Pause),
                Some(button) if shape.is_blue() => blue_button(button),
                Some(button) if shape.is_chrome() => Some(chrome_button(button)),
                Some(button) if shape.is_philips() => Some(philips_button(button)),
                button => button,
            };
            let Some(button) = button else { return false };
            if !repeat {
                down(button);
            }
            true
        });
    }
    // Any key: with Shift involved, the release can carry another character than the press.
    app.on_untyped(move |_| up());
    let weak = app.as_weak();
    move || {
        timer.stop();
        rocker.stop();
        if let Some(app) = weak.upgrade() {
            app.set_down("".into());
        }
        let input = press.borrow_mut().cancel();
        if let Some(input) = input {
            send(input);
        }
    }
}

/// Whole notches of a mouse wheel. Touchpads send many small movements, which add up to them.
fn notches(rest: &Cell<f32>, delta: f32) -> i32 {
    if delta.abs() >= 30.0 {
        rest.set(0.0);
        return delta.signum() as i32;
    }
    let sum = rest.get() + delta / 60.0;
    rest.set(sum.fract());
    sum.trunc() as i32
}

/// Choosing a faceplate, and the show of changing it.
fn faces(app: &App, tx: &Sender<Message>, engine: Arc<Engine>, shape: &Rc<Shape>) {
    // The one chosen last, which may still be on its way in.
    let model = Rc::new(Cell::new(shape.model.get()));
    let index = |m: Model| MODELS.iter().position(|o| *o == m).unwrap_or(0) as i32;
    {
        let (weak, model) = (app.as_weak(), model.clone());
        app.on_pick(move || {
            let app = weak.unwrap();
            if !app.get_loose() {
                app.set_picked(index(model.get()));
                app.set_picker(true);
            }
        });
    }
    {
        let (weak, tx) = (app.as_weak(), tx.clone());
        app.on_turn_hour(move || {
            let app = weak.unwrap();
            let night = !app.get_night();
            app.set_sunset(SUNSET.as_millis() as i64);
            app.set_night(night);
            let _ = tx.send(Message::Night(night));
        });
    }
    let (weak, tx, shape) = (app.as_weak(), tx.clone(), shape.clone());
    app.on_choose(move |chosen| {
        let app = weak.unwrap();
        app.set_picker(false);
        let Some(&wanted) = MODELS.get(chosen as usize) else { return };
        if app.get_changing() || wanted == model.get() {
            return;
        }
        app.set_changing(true);
        engine.wake();
        let (tx, engine, shape) = (tx.clone(), engine.clone(), shape.clone());
        let list: VecDeque<_> = steps(model.replace(wanted), wanted).into();
        perform(app.as_weak(), list, move |app: &App, step| act(app, step, &tx, &engine, &shape));
    });
}

/// Runs the steps one after another.
fn perform(weak: slint::Weak<App>, mut list: VecDeque<(Duration, Step)>, act: impl Fn(&App, Step) + 'static) {
    let Some((wait, step)) = list.pop_front() else {
        if let Some(app) = weak.upgrade() {
            app.set_changing(false);
        }
        return;
    };
    Timer::single_shot(wait, move || {
        let Some(app) = weak.upgrade() else { return };
        act(&app, step);
        perform(weak, list, act);
    });
}

fn act(app: &App, step: Step, tx: &Sender<Message>, engine: &Engine, shape: &Shape) {
    let pose = |pose, time: Duration| {
        app.set_travel(time.as_millis() as i64);
        app.set_pose(match pose {
            Pose::Away => 0,
            Pose::Front => 1,
            Pose::Seated => 2,
        });
    };
    match step {
        Step::Release => drop(tx.send(Message::Fitted(Model::None))),
        Step::Take(model, at) => {
            app.set_loose_model(face_number(model));
            pose(at, Duration::ZERO);
            app.set_loose(true);
            app.set_fitted(false);
        }
        Step::Move(to, time) => pose(to, time),
        Step::Click(model) => {
            engine.click();
            shape.set_model(app, model);
            app.set_fitted(true);
            let _ = tx.send(Message::Fitted(model));
        }
        Step::Clear => app.set_loose(false),
    }
}

/// Redraws what moves: the red faceplate's level meter, or the display of the others.
fn meter(
    app: &App,
    engine: Arc<Engine>,
    shown: Arc<Mutex<Option<Display>>>,
    shape: Rc<Shape>,
    Screens { panel, silver, chrome }: Screens,
) -> Timer {
    let (weak, timer) = (app.as_weak(), Timer::default());
    let meters = RefCell::new([Meter::default(), Meter::default()]);
    let last = RefCell::new((Instant::now(), usize::MAX));
    let waited = Cell::new(Duration::ZERO);
    timer.start(TimerMode::Repeated, FRAME, move || {
        let display = shown.lock().expect("no panics while holding it").clone();
        let live = display.as_ref().is_some_and(|d| d.on);
        let meters_show = !shape.is_philips() && !shape.is_sony();
        let app = weak.unwrap();
        // The car's own lights: they need no radio.
        engine.set_hazard(app.get_hazard() && app.get_dashboard());
        app.set_hazard_lit(engine.hazard_lit());
        engine.listen_to_spotify(live && meters_show && display.as_ref().is_some_and(|d| d.source == Source::Spotify));
        let (then, drawn) = &mut *last.borrow_mut();
        let passed = then.elapsed();
        *then = Instant::now();
        let (peaks, bands) = (engine.take_levels(), engine.take_bands());
        let mut meters = meters.borrow_mut();
        let levels = [0, 1].map(|i| meters[i].update(if live { peaks[i] } else { 0.0 }, passed.as_secs_f32()));
        // A dot's width in pixels, for a display that takes this share of the faceplate, and that 70 % of the dashboard.
        let dot = |share: f32, dots: usize| {
            let share = if app.get_dashboard() { share * 0.697 } else { share };
            ((app.window().size().width as f32 * share / dots as f32).ceil() as usize).clamp(1, 6)
        };
        if shape.is_blue() {
            waited.set(waited.get() + passed);
            if waited.get() < SLOW_FRAME {
                return;
            }
            let passed = waited.take();
            let Some(display) = display.filter(|_| app.get_fitted()) else { return };
            if let Some(picture) = panel.borrow_mut().picture(&display, levels, passed, dot(0.36, WIDTH)) {
                app.set_screen(picture);
            }
            return;
        }
        if shape.is_silver() {
            let Some(display) = display.filter(|_| app.get_fitted()) else { return };
            let bands = if live { bands } else { Default::default() };
            if let Some(picture) = silver.borrow_mut().picture(&display, levels, bands, passed) {
                app.set_silver_text(picture.text.into());
                app.set_silver_bars(picture.bars.into());
                app.set_silver_green(picture.green.into());
                app.set_silver_white(picture.white.into());
            }
            return;
        }
        if shape.is_chrome() {
            let mut chrome = chrome.borrow_mut();
            chrome.hear(if live { bands } else { Default::default() }, passed);
            waited.set(waited.get() + passed);
            if waited.get() < SLOW_FRAME {
                return;
            }
            let passed = waited.take();
            let Some(display) = display.filter(|_| app.get_fitted()) else { return };
            if let Some(picture) = chrome.picture(&display, passed, dot(0.503, DOTS.0)) {
                app.set_dots(picture);
            }
            return;
        }
        if !meters_show {
            return;
        }
        // Redrawing only on visible change keeps an idle window idle.
        let level = levels[0].max(levels[1]);
        let columns = (level * 28.0).round() as usize;
        if columns != *drawn {
            *drawn = columns;
            let (lit, unlit) = meter_commands(level);
            app.set_lit_meter(lit.into());
            app.set_unlit_meter(unlit.into());
        }
    });
    timer
}

/// The width that restores the proportions, following the edge that was dragged.
pub fn fit(before: (f32, f32), now: (f32, f32), aspect: f32) -> f32 {
    let change = |now: f32, before: f32| ((now - before) / before).abs();
    if change(now.0, before.0) >= change(now.1, before.1) { now.0 } else { now.1 * aspect }
}

/// Keeps the window in proportion, and closes cleanly.
fn window_events(app: &App, tx: &Sender<Message>, shape: Rc<Shape>, release: impl Fn() + 'static) {
    let (weak, tx) = (app.as_weak(), tx.clone());
    let settle = Timer::default();
    app.window().on_winit_window_event(move |_, event| {
        match event {
            winit::event::WindowEvent::CloseRequested => {
                quit(&tx);
                return EventResult::PreventDefault;
            }
            winit::event::WindowEvent::Focused(false) => release(),
            winit::event::WindowEvent::Resized(_) => {
                let (weak, tx, shape) = (weak.clone(), tx.clone(), shape.clone());
                settle.start(TimerMode::SingleShot, Duration::from_millis(250), move || {
                    let Some(app) = weak.upgrade() else { return };
                    let window = app.window();
                    if window.is_maximized() || window.is_fullscreen() {
                        return;
                    }
                    let size = window.size().to_logical(window.scale_factor());
                    let now = (size.width, size.height);
                    let (view, aspect) = (shape.view.get(), aspect(shape.view.get(), shape.model.get()));
                    let width = fit(shape.settled.get().unwrap_or(now), now, aspect);
                    let wanted = (width, width / aspect);
                    shape.settled.set(Some(wanted));
                    shape.width().set(Some(width));
                    if (now.0 - wanted.0).abs() > 1.5 || (now.1 - wanted.1).abs() > 1.5 {
                        window.set_size(slint::LogicalSize::new(wanted.0, wanted.1));
                    }
                    let _ = tx.send(Message::Width(view, width));
                });
            }
            _ => {}
        }
        EventResult::Propagate
    });
}

type Rows = [(&'static str, &'static str); 11];

const BLUE_ES: (Rows, Rows) = (
    [
        ("SRC  (S)", "Cambia de fuente. Mantener: apagar"),
        ("Rueda izq.  (↑ ↓)", "Volumen. Pulsar: pausa"),
        ("Rueda der.  (← →)", "Canción; ▲ ▼ carpeta. Mantener: avanzar"),
        ("ENT  (Intro, F)", "Buscar y confirmar. Mantener: menú"),
        ("ESC  (Esc)", "Volver. Mantener: atenuar la luz"),
        ("TEXT  (D)", "Todo, título, artista, álbum, tiempo, hora"),
        ("DISP  (C)", "Siguiente vídeo (Mayús+C: anterior)"),
        ("DISP mantenido  (L)", "Cambiar la disposición de la pantalla"),
        ("OPEN  (J)", "Sacar el disco, o elegir la carpeta (E)"),
        ("Arrastrar", "Mover la ventana; bordes: tamaño"),
        ("P,  Ctrl+Q", "Encender y apagar; cerrar"),
    ],
    [
        ("AUDIO", "Graves, medios y agudos: ▲ ▼ (USB)"),
        ("EQ", "Siguiente ecualización (USB)"),
        ("EQ-EX", "Super graves (USB)"),
        ("FUNC", "Aleatorio. Mantener: repetir"),
        ("NEWS TA  (T)", "Hora"),
        ("1-6 en USB", "Como en la roja; 4 es pausa"),
        ("1-6 en Spotify", "Abrir una lista"),
        ("1-6 mantenido", "Guardar el enlace copiado (Spotify)"),
        ("Espacio", "Pausa"),
        ("V,  N", "Radio o salpicadero; día o noche"),
        ("R  (bandeja)", "Quitar o cambiar la radio"),
    ],
);

const BLUE_EN: (Rows, Rows) = (
    [
        ("SRC  (S)", "Next source. Hold: power off"),
        ("Left knob  (↑ ↓)", "Volume. Press: pause"),
        ("Right knob  (← →)", "Song; ▲ ▼ folder. Hold: seek"),
        ("ENT  (Enter, F)", "Browse and confirm. Hold: menu"),
        ("ESC  (Esc)", "Back. Hold: dim the lights"),
        ("TEXT  (D)", "All, title, artist, album, time, clock"),
        ("DISP  (C)", "Next clip (Shift+C: previous)"),
        ("DISP, held  (L)", "Change the display's layout"),
        ("OPEN  (J)", "Eject the disc, or choose the folder (E)"),
        ("Drag", "Move the window; edges: resize"),
        ("P,  Ctrl+Q", "Power; quit"),
    ],
    [
        ("AUDIO", "Bass, mid and treble: ▲ ▼ (USB)"),
        ("EQ", "Next equaliser curve (USB)"),
        ("EQ-EX", "Super bass (USB)"),
        ("FUNC", "Shuffle. Hold: repeat"),
        ("NEWS TA  (T)", "Clock"),
        ("1-6 on USB", "As on the red one; 4 is pause"),
        ("1-6 on Spotify", "Open a playlist"),
        ("1-6, held", "Store the copied link (Spotify)"),
        ("Space", "Pause"),
        ("V,  N", "Radio or dashboard; day or night"),
        ("R  (tray)", "Remove or change the radio"),
    ],
);

const SILVER_ES: (Rows, Rows) = (
    [
        ("SOURCE  (S)", "Cambia de fuente. Mantener: apagar"),
        ("VOL  (↑ ↓)", "Volumen; en los menús, moverse"),
        ("TUNE/TRACK  (← →)", "Canción. Mantener: avanzar"),
        ("SEL  (Intro)", "Menú y confirmar"),
        ("PTY  (F)", "Buscar música (USB)"),
        ("AF  (Esc)", "Volver"),
        ("DISP  (D)", "Todo, título, artista, álbum, tiempo, hora"),
        ("TA  (C)", "Cambiar el dibujo de las barras"),
        ("OPEN  (J)", "Sacar el disco, o elegir la carpeta (E)"),
        ("Arrastrar", "Mover la ventana; bordes: tamaño"),
        ("P,  Ctrl+Q", "Encender y apagar; cerrar"),
    ],
    [
        ("1  2", "Carpeta anterior y siguiente (USB)"),
        ("3  (Espacio)", "Pausa"),
        ("4", "Aleatorio"),
        ("5", "Volver al principio de la canción"),
        ("6", "Repetir: todo, una, no"),
        ("3-D", "Siguiente ecualización (USB)"),
        ("BAND  (B)", "Spotify: listas o funciones en 1-6"),
        ("1-6 con listas", "Abrir una lista. Mantener: guardar"),
        ("AF mantenido", "Atenuar la luz"),
        ("V,  N", "Radio o salpicadero; día o noche"),
        ("R  (bandeja)", "Quitar o cambiar la radio"),
    ],
);

const SILVER_EN: (Rows, Rows) = (
    [
        ("SOURCE  (S)", "Next source. Hold: power off"),
        ("VOL  (↑ ↓)", "Volume; in menus, move"),
        ("TUNE/TRACK  (← →)", "Song. Hold: seek"),
        ("SEL  (Enter)", "Menu and confirm"),
        ("PTY  (F)", "Browse music (USB)"),
        ("AF  (Esc)", "Back"),
        ("DISP  (D)", "All, title, artist, album, time, clock"),
        ("TA  (C)", "Change how the bars look"),
        ("OPEN  (J)", "Eject the disc, or choose the folder (E)"),
        ("Drag", "Move the window; edges: resize"),
        ("P,  Ctrl+Q", "Power; quit"),
    ],
    [
        ("1  2", "Previous and next folder (USB)"),
        ("3  (Space)", "Pause"),
        ("4", "Shuffle"),
        ("5", "Back to the start of the song"),
        ("6", "Repeat: all, one, off"),
        ("3-D", "Next equaliser curve (USB)"),
        ("BAND  (B)", "Spotify: playlists or functions on 1-6"),
        ("1-6, playlists", "Open a playlist. Hold: store the link"),
        ("AF, held", "Dim the lights"),
        ("V,  N", "Radio or dashboard; day or night"),
        ("R  (tray)", "Remove or change the radio"),
    ],
);

const CHROME_ES: (Rows, Rows) = (
    [
        ("SOURCE  (S)", "Cambia de fuente. Mantener: apagar"),
        ("VOL  (↑ ↓)", "Volumen; en los menús, moverse"),
        ("TUNE/TRACK  (← →)", "Canción. Mantener: avanzar"),
        ("MENU  (Intro)", "Menú y confirmar"),
        ("MENU mantenido  (F)", "Buscar música (USB)"),
        ("← en un menú  (Esc)", "Volver"),
        ("BAND  (Espacio)", "Pausa"),
        ("MUTE  (M)", "Silencio"),
        ("OPEN  (J)", "Sacar el disco, o elegir la carpeta (E)"),
        ("Arrastrar", "Mover la ventana; bordes: tamaño"),
        ("P,  Ctrl+Q", "Encender y apagar; cerrar"),
    ],
    [
        ("DISP  (C)", "Ciudad, mar, montañas, barras o texto"),
        ("DISP mantenido  (D)", "Título, artista, álbum, tiempo, hora"),
        ("DISC  ∧ ∨  (1 2)", "Carpeta siguiente y anterior (USB)"),
        ("HDB", "Super graves (USB)"),
        ("DIM", "Más y menos luz"),
        ("5", "Aleatorio"),
        ("6", "Repetir: todo, una, no"),
        ("B", "Spotify: listas o funciones en 1-6"),
        ("V,  N", "Radio o salpicadero; día o noche"),
        ("R  (bandeja)", "Quitar o cambiar la radio"),
        ("", ""),
    ],
);

const CHROME_EN: (Rows, Rows) = (
    [
        ("SOURCE  (S)", "Next source. Hold: power off"),
        ("VOL  (↑ ↓)", "Volume; in menus, move"),
        ("TUNE/TRACK  (← →)", "Song. Hold: seek"),
        ("MENU  (Enter)", "Menu and confirm"),
        ("MENU, held  (F)", "Browse music (USB)"),
        ("← in a menu  (Esc)", "Back"),
        ("BAND  (Space)", "Pause"),
        ("MUTE  (M)", "Mute"),
        ("OPEN  (J)", "Eject the disc, or choose the folder (E)"),
        ("Drag", "Move the window; edges: resize"),
        ("P,  Ctrl+Q", "Power; quit"),
    ],
    [
        ("DISP  (C)", "City, sea, mountains, bars or text"),
        ("DISP, held  (D)", "Title, artist, album, time, clock"),
        ("DISC  ∧ ∨  (1 2)", "Next and previous folder (USB)"),
        ("HDB", "Super bass (USB)"),
        ("DIM", "More and less light"),
        ("5", "Shuffle"),
        ("6", "Repeat: all, one, off"),
        ("B", "Spotify: playlists or functions on 1-6"),
        ("V,  N", "Radio or dashboard; day or night"),
        ("R  (tray)", "Remove or change the radio"),
        ("", ""),
    ],
);

const PHILIPS_ES: (Rows, Rows) = (
    [
        ("FM  MW  LW", "Tu música, Spotify y CD"),
        ("VOL  (↑ ↓)", "Volumen; al bajar del mínimo se apaga"),
        ("Pulsar VOL  (Espacio)", "Pausa"),
        ("TUN", "Recorrer la canción; en listas, moverse"),
        ("Pulsar TUN  (F, Intro)", "Buscar y confirmar. Mantener: menú"),
        ("◀◀  ▶▶  (← →)", "Canción. Mantener: avanzar"),
        ("◀◀ en listas  (Esc)", "Volver"),
        ("Expulsar  (J)", "Sacar la cinta y volver a meterla"),
        ("Expulsar en CD", "Sacar el disco"),
        ("Arrastrar", "Mover la ventana; bordes: tamaño"),
        ("P,  Ctrl+Q", "Encender y apagar; cerrar"),
    ],
    [
        ("GRAPHIC EQUALIZER", "60 Hz a 10 kHz, ±12 dB (no en Spotify)"),
        ("Doble clic en él", "Dejar esa palanca a cero"),
        ("MONO", "Aleatorio. Mantener: repetir"),
        ("db", "Repetir: todo, una, no"),
        ("ME/CR  (D)", "Título, artista, álbum, tiempo, hora"),
        ("LOUD", "Super graves (no en Spotify)"),
        ("Aguja del dial", "Por dónde va la canción"),
        ("E", "Elegir la carpeta de música"),
        ("B", "Spotify: listas o funciones en 1-6"),
        ("V,  N", "Radio o salpicadero; día o noche"),
        ("R  (bandeja)", "Quitar o cambiar la radio"),
    ],
);

const PHILIPS_EN: (Rows, Rows) = (
    [
        ("FM  MW  LW", "Your music, Spotify and CD"),
        ("VOL  (↑ ↓)", "Volume; below the minimum it is off"),
        ("VOL, pressed  (Space)", "Pause"),
        ("TUN", "Move through the song, or a list"),
        ("TUN, pressed  (F, Enter)", "Browse and confirm. Hold: menu"),
        ("◀◀  ▶▶  (← →)", "Song. Hold: seek"),
        ("◀◀ in lists  (Esc)", "Back"),
        ("Eject  (J)", "Take the tape out, and put it back"),
        ("Eject on CD", "Eject the disc"),
        ("Drag", "Move the window; edges: resize"),
        ("P,  Ctrl+Q", "Power; quit"),
    ],
    [
        ("GRAPHIC EQUALIZER", "60 Hz to 10 kHz, ±12 dB (not Spotify)"),
        ("Double click on it", "Set that slider to zero"),
        ("MONO", "Shuffle. Hold: repeat"),
        ("db", "Repeat: all, one, off"),
        ("ME/CR  (D)", "Title, artist, album, time, clock"),
        ("LOUD", "Super bass (not Spotify)"),
        ("The dial's needle", "How far the song is"),
        ("E", "Choose the music folder"),
        ("B", "Spotify: playlists or functions on 1-6"),
        ("V,  N", "Radio or dashboard; day or night"),
        ("R  (tray)", "Remove or change the radio"),
    ],
);

const SONY_ES: (Rows, Rows) = (
    [
        ("SRC  (S)", "Cambia de fuente. Mantener: apagar"),
        ("Rueda  (↑ ↓, Intro)", "Volumen. Pulsar: menú y confirmar"),
        ("Lupa  (F)", "Buscar música (USB)"),
        ("EQ", "Siguiente ecualización (no en Spotify)"),
        ("EXTRA BASS", "Super graves (no en Spotify)"),
        ("Flecha  (Esc)", "Volver. Mantener: atenuar la luz"),
        ("DSPL  (D)", "Todo, título, artista, álbum, tiempo, hora"),
        ("◀◀  ▶▶  (← →)", "Canción. Mantener: avanzar"),
        ("Expulsar  (J)", "Sacar el disco, o elegir la carpeta (E)"),
        ("Arrastrar", "Mover la ventana; bordes: tamaño"),
        ("P,  Ctrl+Q", "Encender y apagar; cerrar"),
    ],
    [
        ("1  2", "Carpeta anterior y siguiente (USB)"),
        ("3", "Repetir: todo, una, no"),
        ("4", "Aleatorio"),
        ("5", "Volver al principio de la canción"),
        ("6  (Espacio)", "Pausa"),
        ("Tapa del USB", "Tu música"),
        ("Entrada AUX", "Spotify"),
        ("B", "Spotify: listas o funciones en 1-6"),
        ("1-6 con listas", "Abrir una lista. Mantener: guardar"),
        ("V,  N", "Radio o salpicadero; día o noche"),
        ("Triángulo  (R)", "Quitar o cambiar la radio"),
    ],
);

const SONY_EN: (Rows, Rows) = (
    [
        ("SRC  (S)", "Next source. Hold: power off"),
        ("Dial  (↑ ↓, Enter)", "Volume. Press: menu and confirm"),
        ("Magnifier  (F)", "Browse music (USB)"),
        ("EQ", "Next equaliser curve (not Spotify)"),
        ("EXTRA BASS", "Super bass (not Spotify)"),
        ("Arrow  (Esc)", "Back. Hold: dim the lights"),
        ("DSPL  (D)", "All, title, artist, album, time, clock"),
        ("◀◀  ▶▶  (← →)", "Song. Hold: seek"),
        ("Eject  (J)", "Eject the disc, or choose the folder (E)"),
        ("Drag", "Move the window; edges: resize"),
        ("P,  Ctrl+Q", "Power; quit"),
    ],
    [
        ("1  2", "Previous and next folder (USB)"),
        ("3", "Repeat: all, one, off"),
        ("4", "Shuffle"),
        ("5", "Back to the start of the song"),
        ("6  (Space)", "Pause"),
        ("USB cover", "Your music"),
        ("AUX jack", "Spotify"),
        ("B", "Spotify: playlists or functions on 1-6"),
        ("1-6, playlists", "Open a playlist. Hold: store one"),
        ("V,  N", "Radio or dashboard; day or night"),
        ("Triangle  (R)", "Remove or change the radio"),
    ],
);

fn help(app: &App, model: Model) {
    let spanish = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty()))
        .is_some_and(|l| l.starts_with("es"));
    let (title, foot, mut left, mut right): (_, _, Rows, Rows) = if spanish {
        (
            "CONTROLES",
            "Clic o Esc para cerrar. F1 vuelve a mostrarlo.",
            [
                ("SRC  (S)", "Cambia de fuente. Mantener: apagar"),
                ("Rueda  (↑ ↓, Intro)", "Volumen. Pulsar: menú y confirmar"),
                ("Lupa  (F)", "Buscar música (USB)"),
                ("—  (D)", "Todo, título, artista, álbum, tiempo, hora"),
                ("Flecha  (Esc)", "Volver. Mantener: atenuar la luz"),
                ("BAND  (B)", "Spotify: listas o funciones en 1-6"),
                ("BAND mantenido", "Cerrar"),
                ("Expulsar  (J)", "Sacar el disco, o elegir la carpeta (E)"),
                ("Arrastrar", "Mover la ventana; bordes: tamaño"),
                ("P", "Encender y apagar"),
                ("Ctrl+Q", "Cerrar"),
            ],
            [
                ("Pistas  (← →)", "Anterior, siguiente. Mantener: avanzar"),
                ("1  2", "Carpeta anterior y siguiente (USB)"),
                ("3", "Volver al principio de la canción"),
                ("4  (Espacio)", "Pausa"),
                ("5", "Aleatorio"),
                ("6", "Repetir: todo, una, no"),
                ("1-6 con listas", "Abrir una lista de Spotify"),
                ("1-6 mantenido", "Guardar el enlace copiado"),
                ("V,  N", "Radio o salpicadero; día o noche"),
                ("R  (bandeja)", "Quitar o cambiar la radio"),
                ("", ""),
            ],
        )
    } else {
        (
            "CONTROLS",
            "Click or Esc to close. F1 shows this again.",
            [
                ("SRC  (S)", "Next source. Hold: power off"),
                ("Dial  (↑ ↓, Enter)", "Volume. Press: menu and confirm"),
                ("Magnifier  (F)", "Browse music (USB)"),
                ("—  (D)", "All, title, artist, album, time, clock"),
                ("Arrow  (Esc)", "Back. Hold: dim the lights"),
                ("BAND  (B)", "Spotify: playlists or functions on 1-6"),
                ("BAND, held", "Quit"),
                ("Eject  (J)", "Eject the disc, or choose the folder (E)"),
                ("Drag", "Move the window; edges: resize"),
                ("P", "Power"),
                ("Ctrl+Q", "Quit"),
            ],
            [
                ("Track  (← →)", "Previous, next. Hold: seek"),
                ("1  2", "Previous and next folder (USB)"),
                ("3", "Back to the start of the song"),
                ("4  (Space)", "Pause"),
                ("5", "Shuffle"),
                ("6", "Repeat: all, one, off"),
                ("1-6, playlists", "Open a Spotify playlist"),
                ("1-6, held", "Store the copied link"),
                ("V,  N", "Radio or dashboard; day or night"),
                ("R  (tray)", "Remove or change the radio"),
                ("", ""),
            ],
        )
    };
    if model == Model::DehP7600mp {
        (left, right) = if spanish { BLUE_ES } else { BLUE_EN };
    }
    if model == Model::Dfx888 {
        (left, right) = if spanish { SILVER_ES } else { SILVER_EN };
    }
    if model == Model::CqDf801u {
        (left, right) = if spanish { CHROME_ES } else { CHROME_EN };
    }
    if model == Model::Dc480 {
        (left, right) = if spanish { PHILIPS_ES } else { PHILIPS_EN };
    }
    if model == Model::CdxG1200u {
        (left, right) = if spanish { SONY_ES } else { SONY_EN };
    }
    let rows = |rows: Rows| {
        let rows: Vec<HelpRow> =
            rows.iter().map(|(key, does)| HelpRow { key: (*key).into(), does: (*does).into() }).collect();
        ModelRc::new(VecModel::from(rows))
    };
    app.set_no_radio(if spanish { "Sin reproductor" } else { "No radio" }.into());
    app.set_night_hint(if spanish { "Noche" } else { "Night" }.into());
    app.set_day_hint(if spanish { "Día" } else { "Day" }.into());
    app.set_hazard_hint(if spanish { "Luces de emergencia" } else { "Hazard lights" }.into());
    app.set_change_hint(if spanish { "Cambiar radio" } else { "Change radio" }.into());
    app.set_help_title(title.into());
    app.set_help_foot(foot.into());
    app.set_help_left(rows(left));
    app.set_help_right(rows(right));
}
