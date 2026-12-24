use super::{CHANNELS, Shared, Spectrum};
use pipewire as pw;
use pw::context::ContextRc;
use pw::core::CoreRc;
use pw::main_loop::MainLoopRc;
use pw::properties::properties;
use pw::spa;
use pw::stream::{StreamFlags, StreamListener, StreamRc};
use pw::types::ObjectType;
use spa::param::ParamType;
use spa::param::audio::{AudioFormat, AudioInfoRaw};
use spa::pod::serialize::PodSerializer;
use spa::pod::{Object, Pod, Value};
use std::cell::RefCell;
use std::io::Cursor;
use std::rc::Rc;
use std::sync::Arc;

/// Measures what another app plays, for the meters. It takes a copy from PipeWire, so the sound itself
/// does not change, and nothing is kept. It never hears a microphone: without that app, it hears nothing.
pub struct Listener {
    stop: pw::channel::Sender<()>,
}

impl Listener {
    /// Listens to the app called `app`, whenever it plays, until dropped.
    pub fn new(app: &'static str, shared: Arc<Shared>) -> Self {
        let (stop, stopped) = pw::channel::channel();
        let started = std::thread::Builder::new().name("listener".into()).spawn(move || {
            if let Err(e) = run(app, &shared, stopped) {
                eprintln!("cannot listen to {app}: {e}");
            }
        });
        if let Err(e) = started {
            eprintln!("cannot listen to {app}: {e}");
        }
        Self { stop }
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        // Fails only if the thread is already gone.
        let _ = self.stop.send(());
    }
}

/// A connection to one node.
struct Heard {
    node: u32,
    // In this order: the stream goes last.
    _events: StreamListener<Meters>,
    _stream: StreamRc,
}

struct Meters {
    shared: Arc<Shared>,
    spectrum: Spectrum,
    samples: Vec<f32>,
}

fn run(app: &'static str, shared: &Arc<Shared>, stopped: pw::channel::Receiver<()>) -> Result<(), pw::Error> {
    pw::init();
    let main = MainLoopRc::new(None)?;
    let context = ContextRc::new(&main, None)?;
    let core = context.connect_rc(None)?;
    let registry = core.get_registry_rc()?;
    let quit = main.clone();
    let _stop = stopped.attach(main.loop_(), move |()| quit.quit());

    let heard = Rc::new(RefCell::new(None::<Heard>));
    let (last, shared) = (heard.clone(), shared.clone());
    let _events = registry
        .add_listener_local()
        .global(move |global| {
            let Some(props) = global.props.filter(|_| global.type_ == ObjectType::Node) else { return };
            let is = |key, value: &str| props.get(key).is_some_and(|v| v.eq_ignore_ascii_case(value));
            if !is("media.class", "Stream/Output/Audio") || !(is("application.name", app) || is("node.name", app)) {
                return;
            }
            let Some(serial) = props.get("object.serial") else { return };
            match hear(&core, global.id, serial, &shared) {
                Ok(new) => *last.borrow_mut() = Some(new),
                Err(e) => eprintln!("cannot listen to {app}: {e}"),
            }
        })
        .global_remove(move |id| {
            let mut heard = heard.borrow_mut();
            if heard.as_ref().is_some_and(|h| h.node == id) {
                *heard = None;
            }
        })
        .register();
    main.run();
    Ok(())
}

fn hear(core: &CoreRc, node: u32, serial: &str, shared: &Arc<Shared>) -> Result<Heard, pw::Error> {
    let props = properties! {
        "media.type" => "Audio",
        "media.category" => "Capture",
        // Internal: the desktop does not list it among the apps that record.
        "media.class" => "Stream/Input/Audio/Internal",
        "stream.monitor" => "true",
        "target.object" => serial,
        // Without these it would be given the microphone when the app stops playing.
        "node.dont-fallback" => "true",
        "node.dont-reconnect" => "true",
    };
    let stream = StreamRc::new(core.clone(), "onedin-meters", props)?;
    let meters = Meters { shared: shared.clone(), spectrum: Spectrum::new(48_000), samples: vec![] };
    let events = stream
        .add_local_listener_with_user_data(meters)
        .param_changed(|_, meters, id, param| {
            let mut info = AudioInfoRaw::new();
            if let Some(param) = param
                && id == ParamType::Format.as_raw()
                && info.parse(param).is_ok()
                && info.rate() > 0
            {
                meters.spectrum = Spectrum::new(info.rate());
            }
        })
        .process(|stream, Meters { shared, spectrum, samples }| {
            let Some(mut buffer) = stream.dequeue_buffer() else { return };
            let Some(data) = buffer.datas_mut().first_mut() else { return };
            let (start, size) = (data.chunk().offset() as usize, data.chunk().size() as usize);
            let Some(bytes) = data.data().and_then(|d| d.get(start..start + size)) else { return };
            samples.clear();
            samples.extend(bytes.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)));
            shared.measure(spectrum, samples);
        })
        .register()?;

    let mut info = AudioInfoRaw::new();
    info.set_format(AudioFormat::F32LE);
    info.set_channels(CHANNELS as u32);
    let mut position = info.position();
    position[..CHANNELS].copy_from_slice(&[spa::sys::SPA_AUDIO_CHANNEL_FL, spa::sys::SPA_AUDIO_CHANNEL_FR]);
    info.set_position(position);
    let format = Value::Object(Object {
        type_: spa::utils::SpaTypes::ObjectParamFormat.as_raw(),
        id: ParamType::EnumFormat.as_raw(),
        properties: info.into(),
    });
    let format = PodSerializer::serialize(Cursor::new(vec![]), &format).expect("memory takes any write").0.into_inner();
    let mut formats = [Pod::from_bytes(&format).expect("it was just written")];
    let flags = StreamFlags::AUTOCONNECT | StreamFlags::MAP_BUFFERS;
    stream.connect(spa::utils::Direction::Input, None, flags, &mut formats)?;
    Ok(Heard { node, _events: events, _stream: stream })
}
