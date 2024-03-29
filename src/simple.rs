use std::process::exit;
use std::rc::Rc;
use std::cell::RefCell;
use std::ops::Deref;
use pulse::callbacks::ListResult;
use pulse::context::introspect::SinkInputInfo;
use pulse::mainloop::standard::Mainloop;
use pulse::context::{Context, FlagSet as ContextFlagSet};
use pulse::stream::{FlagSet as StreamFlagSet, SeekMode, Stream};
use pulse::sample::Spec;
use pulse::proplist::Proplist;
use pulse::mainloop::standard::IterateResult;
use pulse::volume::{ChannelVolumes, Volume, VolumeLinear};

use crate::APPLICATION_NAME;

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
        let stream = Rc::new(RefCell::new(Stream::new(&mut self.context.borrow_mut(), &format!("{}-Music", APPLICATION_NAME).to_string(), &spec, None).expect("Failed to create stream")));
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
        let introspector = context.introspect();
        let mut introspector2 = context.introspect();
        let mut channel_volumes = ChannelVolumes::default();

        self.volume = new_volume;

        introspector.get_sink_input_info_list(move |result: ListResult<&SinkInputInfo>| {
            match result {
                ListResult::Item(sink_input) => {
                    if let Some(name) = &sink_input.name {
                        if name == &format!("{}-Music", APPLICATION_NAME).to_string() {
                            let new_volume_clamped = Volume::from(VolumeLinear(((new_volume as f32) / 100.0).into()));
                            channel_volumes.set(2, new_volume_clamped);

                            introspector2.set_sink_input_volume(
                                sink_input.index,
                                &channel_volumes,
                                None
                            );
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
    }

    pub fn set_mute(&mut self, new_muted: bool) {
        let context = self.context.borrow_mut();
        let introspector = context.introspect();
        let mut introspector2 = context.introspect();

        self.muted = new_muted;

        let volum = self.volume;

        introspector.get_sink_input_info_list(move |result: ListResult<&SinkInputInfo>| {
            match result {
                ListResult::Item(sink_input) => {
                    if let Some(name) = &sink_input.name {
                        if name == &format!("{}-Music", APPLICATION_NAME).to_string() {
                            let mut channel_volumes = ChannelVolumes::default();

                            if new_muted {
                                channel_volumes.set(2, Volume::MUTED);
                            } else {
                                let new_volume_clamped = Volume::from(VolumeLinear(((volum as f32) / 100.0).into()));
                                channel_volumes.set(2, new_volume_clamped);
                            }

                            introspector2.set_sink_input_volume(
                                sink_input.index,
                                &channel_volumes,
                                None
                            );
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
    }
}


/*
* [
* Tag { std_key: Some(TrackTitle), key: "TIT2", value: String("Ball Cap") }, 
* Tag { std_key: Some(Artist), key: "TPE1", value: String("Mother Mother") }, 
* Tag { std_key: Some(TrackNumber), key: "TRCK", value: String("10/13") }, 
* Tag { std_key: Some(Album), key: "TALB", value: String("Touch Up") }, 
* Tag { std_key: Some(DiscNumber), key: "TPOS", value: String("1/1") }, 
* Tag { std_key: Some(Date), key: "TDRC", value: String("2007-05-08") }, 
* Tag { std_key: Some(Rating), key: "POPM:", value: UnsignedInt(94) }, 
* Tag { std_key: Some(Date), key: "TYER", value: String("2007") }, 
* Tag { std_key: Some(EncodedBy), key: "TENC", value: String("Last Gang") }, 
* Tag { std_key: Some(IdentIsrc), key: "TSRC", value: String("CAL450793910") }, 
* Tag { std_key: Some(AlbumArtist), key: "TPE2", value: String("Mother Mother") }, 
* Tag { std_key: Some(Encoder), key: "TSSE", value: String("Lavf58.76.100") }, 
* Tag { std_key: Some(UrlSource), key: "WOAS", value: String("https://open.spotify.com/track/2cwL2tXiLlbG61BJsDskpS") }, 
* Tag { std_key: Some(Copyright), key: "TCOP", value: String("2007 Last Gang Records Inc.") }, 
* Tag { std_key: Some(Comment), key:"COMM", value: String("https://music.youtube.com/watch?v=NebxYZYM0-g") }, 
* Tag { std_key: Some(Lyrics), key: "USLT", value: String("[Verse 1]\nI like the treetops\n'Cause they're reaching just like me\nAnd I'm tied up in knots\nLike the brambles and the weeds\nI am the rooster in the morning\nYou can hear me cock-a-doodling\nYeah\n\n[Verse 2]\nI like the people\nStanding on the street\n'Cause they are dumb-faced\nDumb-faced just like me\nThey're asking, \"What we supposed to do?\nWe got our left foot in our right shoe\"\nOh, what to do, yeah\n\n[Chorus]\nAnd I wear my ball cap to hide my big eyes\nAnd you wear your black dress to hide your big thighs\nOh, baby, baby, I'll lose my ball cap\nWell, only if you expose your loose fat\n\n[Bridge]\nOh, don't you know thatbeauty is only skin deep?\nWell, baby, baby, come on and skin me\nI like the biggins\nOnly 'cause they make me look real thin\nYeah\n\n[Verse 1]\nI like the treetops\n'Cause they're reaching just like me\nAnd I'm tied up in knots\nLike the brambles and the weeds\nI am the rooster in the morning\nYou can hearme cock-a-doodling\nYeah") }]
*/
