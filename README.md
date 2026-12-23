# Glimmerbeat — a music visualizer for Linux

![Abyss, the first Glimmerbeat effect: rings of light spiralling into the dark in time with a beat](docs/media/abyss.webp)

**Glimmerbeat turns whatever your computer is playing into a hypnotic, audio-reactive light show.** Spotify, a browser tab, a local player: if you can hear it, Glimmerbeat can draw it. No file import, no account, no microphone needed.

[Polski opis](README.pl.md)

## Features

- **Listens to system audio** through PipeWire. The microphone is opened only if you choose it.
- **Abyss**, an endless spiral tunnel: bass thickens and brightens the rings, mids ripple their edges, highs throw sparks, and the colour follows the tone of the sound.
- **Fireflies**: warm points of light drifting in the dark. Bass pushes the swarm apart, treble makes single ones flash, and silence slows them down.
- **Fireworks**: every strong beat bursts into sparks over a dark horizon, bigger for a stronger beat; a jump in loudness sets off a salvo, and calm music still gets a small burst now and then.
- **Ripples**: rain on dark water. Bass makes wide rings, treble brings more drops, and silence leaves one slow drop at a time.
- **Tunnel**: rings of light flying towards you at the music's tempo. Bass widens them, a beat lights them up, and silence leaves a slow glide.
- **Kaleidoscope**: a mirrored pattern that keeps reshaping itself. Mids drive the change, bass opens it, treble turns the colours, and now and then a beat changes the number of mirrors.
- **Night sky**: stars, the Milky Way and an aurora over dark hills, fading from one into the next. Bass swells the stars and lengthens the aurora, beats send a ring of light across and sometimes a shooting star, and silence leaves a calm blue night.
- **Stardust**, a dancer made of thousands of glowing points of light: she moves to the tempo of the music using real dancers' motion capture, bursts into a cloud when the sound surges and settles into dust in silence.
- **Maze**: a run through endless corridors of milky light, seen by the runner. The tempo sets the pace, turns start on the beat, a jump in loudness sends you sprinting, and silence slows to a stroll.
- **Flash limiter** that cannot be switched off.
- Sensitivity, picture delay (for Bluetooth headphones), three quality levels, full screen.
- English and Polish interface.
- Written in Rust on `wgpu`: Vulkan, with an OpenGL fallback.

![Fireflies, fireworks and ripples](docs/media/tour1.webp)

![Tunnel and kaleidoscope](docs/media/tour2.webp)

![Running through the maze of light](docs/media/maze.webp)

![Night sky: stars, then the Milky Way, then the aurora](docs/media/night-sky.webp)

![Stardust, the dancer of light, bursting into a cloud and gathering again](docs/media/stardust.webp)

Windows and Android are planned. Stardust finds the beat in music with a clear rhythm; expect her steps to follow it closely rather than perfectly.

## Install

There are no packages yet; you build it from source. You need a Linux desktop with PipeWire and Rust 1.95 or newer ([rustup](https://rustup.rs)).

On Debian and Ubuntu:

```bash
sudo apt install build-essential pkg-config libasound2-dev libpipewire-0.3-dev libclang-dev
git clone https://github.com/danieljan777/glimmerbeat.git
cd glimmerbeat
cargo run --release -p glimmerbeat
```

Play some music and the picture follows. It has been tried on Ubuntu only; reports from other distributions are welcome.

## Controls

Move the mouse to bring up the bar. It hides after 3 seconds.

| Key | Action |
|---|---|
| `1` | Abyss |
| `2` | Fireflies |
| `3` | Fireworks |
| `4` | Night sky |
| `5` | Stardust |
| `6` | Ripples |
| `7` | Tunnel |
| `8` | Kaleidoscope |
| `9` | Maze |
| `F` | full screen on or off |
| `Esc` | leave full screen |

Settings are kept in `~/.config/glimmerbeat/settings.toml`. `--stats` prints frames per second.

## Questions

**Is my audio recorded or sent anywhere?** No. It is analysed in memory and thrown away. The program has no networking code. The choice of microphone is not remembered between runs.

**The picture runs ahead of the sound on my headphones.** Bluetooth adds delay. Open *Settings* on the bar and raise *Picture delay* until the beats line up.

**Nothing moves.** Check that sound plays on your default output. If capture fails, the program says so and offers the microphone instead.

**Known limitations.** While the window is visible it keeps one processor core busy, which costs battery. Some desktops may show occasional dropped frames.

## Photosensitivity warning

This program shows moving, flashing-to-the-beat imagery. It limits how fast the average brightness of the screen can rise, but that is a reduction of risk, **not a medical guarantee**. If you or someone watching has photosensitive epilepsy, or feels dizzy or unwell, do not use it.

## Development

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

The rendering tests need a graphics adapter (a software one such as Mesa's lavapipe is enough). `cargo run -p glimmerbeat-audio --example levels` shows the captured levels in a terminal. The design notes in [docs/](docs/) are in Polish.

| Crate | Does |
|---|---|
| `crates/audio` | captures sound |
| `crates/analysis` | bands, beats, tempo, loudness |
| `crates/effects` | Abyss, Fireflies, Fireworks, Night sky, Stardust, Ripples, Tunnel, Kaleidoscope, Maze, bloom, flash limiter |
| `crates/app` | window, controls, settings |

## Acknowledgments

The dance motions in Stardust come from the data used in this project, obtained from [mocap.cs.cmu.edu](http://mocap.cs.cmu.edu). The database was created with funding from NSF EIA-0196217. BVH conversion by Bruce Hahne ([cgspeed.com](http://www.cgspeed.com)). Details: [SOURCES.md](crates/effects/assets/SOURCES.md).

## License

[MIT](LICENSE)
