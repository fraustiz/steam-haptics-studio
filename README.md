# Steam Haptics Studio

*[Version française](README.fr.md)*

A MIDI haptic player for the **Steam Controller 2026**: browse a folder of MIDI files, play
them on the controller's four haptic actuators, and **navigate inside the song** — which the
command-line tool it descends from cannot do.

Native desktop application written in Rust with [egui](https://github.com/emilk/egui).
A single binary, no web runtime.

## Why

[SteamHapticsSinger](https://github.com/CrazyCritic89/SteamHapticsSinger) plays a MIDI file on
a Steam Controller's haptics, start to finish, from the command line. There is no pause, no
position, no way to jump to 1:12 — and no way to see what a library contains.

Steam Haptics Studio gives you both: a browsable library, and an exact seek. Clicking the
piano roll silences the four actuators, binary-searches the note list, and resumes at that
instant. It costs microseconds, because the player is native Rust talking HID directly rather
than a subprocess being restarted.

## Running

Double-click **`run.bat`** (it compiles the binary if it is missing). You can also drop a
folder or a `.mid` file onto it. **`diagnostic.bat`** prints the HID enumeration trace — use
it when the controller is not detected.

The binary lives at `target\release\steam-haptics-studio.exe`. It is self-contained: it
depends only on system DLLs, so you can copy it elsewhere or make a shortcut to it.

From a command line:

```bash
cargo run                  # opens the last used library
cargo run -- <folder>      # opens a library
cargo run -- <file.mid>    # opens a song and its folder
cargo run -- --lang fr     # forces the language for this run (en / fr)
cargo run -- --devices     # HID enumeration trace
cargo test                 # test suite
```

The root folder, the window geometry and the language are remembered between runs.

## What it does

- Browsable tree of the `.mid` / `.midi` files under a folder, recursive. Folders holding no
  MIDI are dropped.
- Four-lane piano roll, one lane per actuator, with a playhead. Click or drag anywhere to
  jump there.
- Zoom and scroll: the mouse wheel zooms around the cursor, <kbd>Shift</kbd>+wheel scrolls,
  and **Follow** re-centres on the playhead when it leaves the view. A long song opens on a
  20-second window rather than crushed into one screen.
- Transport: play, pause, stop, loop, next / previous file.
- Settings you can change while playing: swap rumble / trackpad, limit to two channels,
  velocity-to-gain, note-off before note-on, tick interval, per-actuator gain.
- Per-file diagnosis: ignored channels and overlapping notes — the two usual reasons an
  unprepared MIDI sounds wrong.
- **Test scale** button: a rising C major, to check the tuning by ear.
- English and French, switchable from the status bar. Defaults to your system language.

Only MIDI channels 0 to 3 are played — there are four actuators. Anything above is counted
and reported. An actuator is monophonic, so notes overlapping on the same channel are
reported too: a chord will not come out as a chord.

## Hardware

Steam Controller 2026 only (VID `0x28DE`, PID `0x1302`, puck `0x1304`). Reaching the
controller through the puck is normal and supported.

With no controller plugged in the application stays fully usable — it loads, draws and seeks;
only the haptic feedback is missing. A fresh enumeration is attempted on every play, and the
status bar offers a reconnect button.

If the controller is not found, press **Diagnostic**: it lists every Valve device hidapi can
see with its usage page, whether it opens, and whether it is streaming. The upstream
criterion is a device on usage page `0xFF00` that actually emits data.

## Building

Needs a Rust toolchain and, on Windows, the MSVC build tools.

```bash
cargo build --release
```

## Credits

The haptic protocol, the frequency tables and the channel-to-actuator mapping come from
[SteamHapticsSinger](https://github.com/CrazyCritic89/SteamHapticsSinger) by CrazyCritic89,
itself derived from SteamControllerSinger by Pila, under the BSD 3-Clause licence.

This project is distributed under that same licence — see [`LICENSE`](LICENSE), with the
verbatim upstream file kept in [`LICENSE-UPSTREAM`](LICENSE-UPSTREAM). No additional
copyright is claimed over the code written here; the only copyright holders are the upstream
authors, whose notice the licence requires to be retained.

The upstream arithmetic is reproduced as-is, including the `freq % 0xFF` / `freq / 0xFF`
split, which is not a byte split and diverges from one as soon as `freq >= 255`. The
frequency tables were calibrated against that code; "fixing" it would put playback out of
tune.
