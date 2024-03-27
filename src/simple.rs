use std::process::exit;
use std::rc::Rc;
use std::cell::RefCell;
use std::ops::Deref;
use std::sync::{Arc, Mutex};
use pulse::callbacks::ListResult;
use pulse::context::introspect::SinkInputInfo;
use pulse::mainloop::standard::Mainloop;
use pulse::context::{Context, FlagSet as ContextFlagSet};
use pulse::stream::{FlagSet as StreamFlagSet, SeekMode, Stream};
use pulse::sample::Spec;
use pulse::proplist::Proplist;
use pulse::mainloop::standard::IterateResult;
use pulse::volume::{ChannelVolumes, Volume, VolumeLinear};

#[derive(Clone)]
pub struct Simple {
    pub mainloop: Rc<RefCell<Mainloop>>,
    pub context: Rc<RefCell<Context>>,
    pub stream: Option<Rc<RefCell<Stream>>>,
    pub muted: bool,
    pub volume: u8
}

impl Simple {
    pub fn new(volume: u8) -> Option<Self> {
        let mut proplist = Proplist::new().expect("Failed to get proplist");
        proplist.set_str(pulse::proplist::properties::APPLICATION_NAME, "FooApp").expect("Failed to set proplist data");

        let mainloop = Rc::new(RefCell::new(Mainloop::new().expect("Failed to create mainloop")));

        let context = Rc::new(RefCell::new(Context::new_with_proplist(
            mainloop.borrow().deref(), "FooAppContext", &proplist
        ).expect("Failed to create context")));

        context.borrow_mut().connect(None, ContextFlagSet::NOFLAGS, None).expect("Failed to connect");

        while let IterateResult::Success(_) = mainloop.borrow_mut().iterate(false) {
            match context.borrow().get_state() {
                pulse::context::State::Ready => break,
                pulse::context::State::Failed | pulse::context::State::Terminated => return None,
                _ => {},
            }
        }

        Some(Self { 
            mainloop,
            context,
            stream: None,
            muted: false,
            volume
        })
    }

    pub fn build_stream(&mut self, spec: Spec) -> Option<()> {
        assert!(spec.is_valid());

        let mut channel_volumes = ChannelVolumes::default();
        channel_volumes.set(2, Volume::NORMAL);
        assert!(channel_volumes.is_valid());
        let stream = Rc::new(RefCell::new(Stream::new(&mut self.context.borrow_mut(), "Lily-Music", &spec, None).expect("Failed to create stream")));
        stream.borrow_mut().connect_playback(
            None,                                   // dev
            None,                                   // aatr
            StreamFlagSet::START_CORKED,            // flags
            Some(&channel_volumes),                                   // volume
            None,                                   // Sync stream
        ).expect("Failed to connect playback");


        stream.borrow_mut().set_overflow_callback(Some(Box::new(|| {
            println!("Buffer overflow occurred!");
            exit(0);
        })));

        while let IterateResult::Success(_) = self.mainloop.borrow_mut().iterate(false) {
            match stream.borrow().get_state() {
                pulse::stream::State::Ready => break,
                pulse::stream::State::Failed | pulse::stream::State::Terminated => return None,
                _ => {},
            }
        }

        self.stream = Some(stream);

        Some(())
    }

    pub fn destroy_stream(&mut self) {
        if let Some(stream) = &self.stream {
            let mut stream = stream.borrow_mut();
            let _ = stream.disconnect();
        }

        let mut context = self.context.borrow_mut();
        let _ = context.disconnect();
    }

    pub fn write(&mut self, bytes: &[u8]) {
        if let Some(stream) = &self.stream {
            let mut stream = stream.borrow_mut();
            if let Err(e) = stream.write(bytes, None, 0, SeekMode::Relative) {
                eprintln!("Error writing to stream: {:}", e);
                return;
            }

            if stream.is_corked().unwrap_or(false) {
                stream.uncork(None);
            }

            while stream.writable_size().unwrap_or(0) == 0 {
                match self.mainloop.borrow_mut().iterate(false) {
                    IterateResult::Quit(_) | IterateResult::Err(_) => {
                        eprintln!("Error in mainloop, quitting...");
                        return;
                    },
                    IterateResult::Success(_) => {},
                }
            }
        }
    }

    pub fn set_volume(&mut self, new_volume: u8) {
        let context = self.context.borrow_mut();
        let mut introspector = context.introspect();
        let mut channel_volumes = ChannelVolumes::default();
        let index = Arc::new(Mutex::new(None));
        let index_clone = index.clone();

        introspector.get_sink_input_info_list(move |result: ListResult<&SinkInputInfo>| {
            match result {
                ListResult::Item(sink_input) => {
                    if let Some(name) = &sink_input.name {
                        if name == "Lily-Music" {
                            let mut idx = index_clone.lock().unwrap();
                            *idx = Some(sink_input.index);
                        }
                    }
                }
                ListResult::End => {},
                ListResult::Error => {
                    // This should be some kind of log, not printing
                    eprintln!("Error retrieving sink input info.");
                }
            }
        });

        let final_index = *index.lock().unwrap();

        self.volume = new_volume;

        let new_volume_clamped = Volume::from(VolumeLinear(((self.volume as f32) / 100.0).into()));
        channel_volumes.set(2, new_volume_clamped);

        if let Some(final_index) = final_index {
            introspector.set_sink_input_volume(
                final_index,
                &channel_volumes,
                None
            );
        }
    }

    pub fn set_mute(&mut self, new_muted: bool) {
        let context = self.context.borrow_mut();
        let mut introspector = context.introspect();
        let index = Arc::new(Mutex::new(None));
        let index_clone = index.clone();

        introspector.get_sink_input_info_list(move |result: ListResult<&SinkInputInfo>| {
            match result {
                ListResult::Item(sink_input) => {
                    if let Some(name) = &sink_input.name {
                        if name == "Lily-Music" {
                            let mut idx = index_clone.lock().unwrap();
                            *idx = Some(sink_input.index);
                            return;
                        }
                    }
                }
                ListResult::End  => {},
                ListResult::Error => {
                    // This should be some kind of log, not printing
                    eprintln!("Error retrieving sink input info.");
                }
            }
        });

        let final_index = *index.lock().unwrap();

        let mut channel_volumes = ChannelVolumes::default();

        self.muted = new_muted;

        if new_muted {
            channel_volumes.set(2, Volume::MUTED);
        } else {
            let new_volume_clamped = Volume::from(VolumeLinear(((self.volume as f32) / 100.0).into()));
            channel_volumes.set(2, new_volume_clamped);
        }

        if let Some(final_index) = final_index {
            introspector.set_sink_input_volume(
                final_index,
                &channel_volumes,
                None
            );
        } else {
            println!("no final index?");
        }
    }
}
