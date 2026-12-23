//! The bell sound.

use std::io::Cursor;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::mpsc::{Sender, channel};

use gpui::Context;
use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player};
use vanitty_config::Bell;
use vanitty_host::host::file_url_path;

use super::TerminalView;

/// Source: <https://freesound.org/people/altemark/sounds/45759/>
/// Released under the Creative Commons Attribution 3.0 Unported (CC BY 3.0)
/// license by 'altemark'. Same sound Hyper uses.
const DEFAULT: &[u8] = include_bytes!("../../assets/sounds/bell.mp3");
/// Largest sound file read.
const MAX_BYTES: u64 = 4 * 1024 * 1024;

impl TerminalView {
    pub(super) fn ring(&self, _cx: &Context<Self>) {
        if self.config.bell == Bell::Sound {
            let custom = self.config.bell_sound_url.as_ref();
            play(custom.or(self.config.bell_sound.as_ref()).cloned());
        }
    }
}

/// Plays a sound file, or the default sound. Playing takes its own thread:
/// opening the audio device can block, and it must stay open to be heard.
fn play(custom: Option<String>) {
    static PLAYER: OnceLock<Sender<Option<String>>> = OnceLock::new();
    let sender = PLAYER.get_or_init(|| {
        let (sender, requests) = channel::<Option<String>>();
        let started = std::thread::Builder::new()
            .name("bell".into())
            .spawn(move || {
                let mut output = None;
                while let Ok(mut custom) = requests.recv() {
                    // A burst of bells rings once.
                    while let Ok(newer) = requests.try_recv() {
                        custom = newer;
                    }
                    if let Err(error) = sound(custom, &mut output) {
                        log::warn!("can't play the bell: {error:#}");
                        output = None;
                    }
                }
            });
        if let Err(error) = started {
            log::warn!("can't play the bell: {error}");
        }
        sender
    });
    let _ = sender.send(custom);
}

fn sound(custom: Option<String>, output: &mut Option<MixerDeviceSink>) -> anyhow::Result<()> {
    let bytes = match custom.filter(|c| !c.is_empty()) {
        None => DEFAULT.to_vec(),
        Some(file) => {
            let path = file_url_path(&file).unwrap_or_else(|| PathBuf::from(&file));
            anyhow::ensure!(
                path.metadata()?.len() <= MAX_BYTES,
                "{file} is too large for a bell"
            );
            std::fs::read(path)?
        }
    };
    let decoder = Decoder::new(Cursor::new(bytes))?;
    if output.is_none() {
        let mut device = DeviceSinkBuilder::open_default_sink()?;
        device.log_on_drop(false);
        *output = Some(device);
    }
    if let Some(device) = output {
        let player = Player::connect_new(device.mixer());
        player.append(decoder);
        player.sleep_until_end();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use rodio::Source as _;

    use super::*;

    #[test]
    fn the_default_sound_decodes() {
        let sound = Decoder::new(Cursor::new(DEFAULT)).unwrap();
        assert!(sound.sample_rate().get() >= 8000);
        assert!(sound.count() > 100);
    }
}
