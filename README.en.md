<div align="center">

<img src="docs/img/vela.png" width="120" alt="Vela icon: a blue switch, turned on">

# Vela

**Your computer stays awake for as long as you say.<br>Windows, macOS and Linux.**

[Install](#install) &nbsp;·&nbsp; [Use](#use) &nbsp;·&nbsp; [Good to know](#good-to-know) &nbsp;·&nbsp; [Español](README.md)

<br>

<img src="docs/img/portada-en.png" alt="Vela with two hours to go in OLED mode and, next to it, its settings">

</div>

A long download, a build, a presentation, some music. Click the icon next to the clock, choose how long, and the computer won't go to
sleep. When the time is up, everything goes back to normal.

## Two ways to stay awake

| | The computer | The display | Good for |
|---|---|---|---|
| **Pantalla** (display) | stays awake | always on | presentations, reading, keeping an eye on something |
| **OLED** | stays awake | turns off when it normally would | downloads, builds, music |

OLED mode lets the display rest while the computer keeps working, so the panel doesn't burn in.

## What else it does

- **Any length of time.** From 15 minutes to 8 hours, until a set time, or with no limit. You can also drag along the bars: each one is
  a quarter of an hour.
- **Turns itself on** while an app you choose is open, such as Zoom or OBS, and off when you close it.
- **Looks after your battery.** At 20% or less it pauses, and it resumes when you plug in. You set the limit.
- **A shortcut that works anywhere** to turn it on and off.
- **In the terminal too**, with `vela-cli 2h`.
- **Light.** A single file of just over 1 MB on Windows. With the panel closed it uses no CPU.
- **Updates itself.** It downloads the new version, checks it, and switches over when you aren't using it. You can turn this off.
- **Yours.** No account, no telemetry. The only thing it does online is check GitHub for a new version.

<div align="center">
<img src="docs/img/pantallas.png" width="820" alt="The three Vela screens: home, choosing a time, and settings">
</div>

## Use

Click the icon to open the panel. Right-click for a short menu.

| The icon | Means |
|---|---|
| blue, to the right | awake |
| outline only, to the left | off: the computer will sleep when it normally would |
| two bars | paused because of the battery |

| | Windows and Linux | Mac |
|---|---|---|
| Turn on and off, from any app | `Ctrl` `Alt` `Z` | `⌥` `⌘` `Z` |
| Settings | `Ctrl` `,` | `⌘` `,` |
| Close the panel | `Esc` or `Ctrl` `W` | `Esc` or `⌘` `W` |
| Quit, with the panel open | `Ctrl` `Q` | `⌘` `Q` |

`Tab` moves through the buttons and `Enter` presses them.

### In the terminal

```console
$ vela-cli 1h30                      # for an hour and a half
$ vela-cli --oled --hasta 23:00      # until 23:00; the display may turn off
$ vela-cli --con zoom,obs64          # only while one of these is open
$ vela-cli estado                    # what it sees on this computer
```

Stop it with `Ctrl` `C`, on the Mac too.

## Install

| | Download |
|---|---|
| **Windows** | [Installer](https://github.com/SifG22-Team/vela/releases/latest/download/Vela-Setup.exe) · without installing: [Intel or AMD](https://github.com/SifG22-Team/vela/releases/latest/download/vela-windows-x64.exe), [ARM](https://github.com/SifG22-Team/vela/releases/latest/download/vela-windows-arm64.exe) |
| **Mac** | [Vela.dmg](https://github.com/SifG22-Team/vela/releases/latest/download/Vela.dmg), for Apple silicon and Intel |
| **Linux** | Ubuntu, Mint and Debian: [Intel or AMD](https://github.com/SifG22-Team/vela/releases/latest/download/vela-linux-x64.deb), [ARM](https://github.com/SifG22-Team/vela/releases/latest/download/vela-linux-arm64.deb) · others, without installing: [Intel or AMD](https://github.com/SifG22-Team/vela/releases/latest/download/vela-linux-x64), [ARM](https://github.com/SifG22-Team/vela/releases/latest/download/vela-linux-arm64) |

- **Windows:** the installer works on every PC and doesn't ask for an administrator. The first time, Windows warns that it doesn't know the
  author, because the file isn't signed: click "More info", then "Run anyway".
- **Mac:** open the disk, drag Vela to Applications and open it from there. It isn't signed with an Apple account, so the first time you have to allow it
  in System Settings → Privacy & Security → "Open Anyway".
- **Linux:** double-click the `.deb` or install it with `sudo apt install ./vela-linux-x64.deb`. It works on Ubuntu 22.04, Debian 12 or
  newer. On other systems, make the plain file executable with `chmod +x vela-linux-x64` and open it.

From then on it updates itself. With the `.deb`, the panel tells you instead, because the system has to ask for your password.

The terminal version, `vela-cli`, comes with the `.deb` and inside the Mac app. For anything else, it's on
[the downloads page](../../releases/latest).

To start it with the computer, turn that on in the app's own settings.

### Building it

It takes a couple of minutes and only needs [Rust](https://rustup.rs) 1.92 or later:

```console
$ git clone https://github.com/SifG22-Team/vela
$ cd vela
$ cargo build --release
```

- **Windows:** open `target\release\vela.exe`. Keep it wherever you like.
- **macOS:** `sh herramientas/empaquetar-mac.sh` creates `target/Vela.app`; move it to Applications.
- **Linux:** `sh herramientas/instalar-linux.sh` installs it in `~/.local` and adds it to the menu.

## Good to know

- **Windows on battery.** On laptops with Modern Standby (most recent ones), Windows
  [cuts OLED mode off](https://learn.microsoft.com/windows/win32/api/winbase/nf-winbase-powersetrequest) about five minutes after it
  would normally sleep. This doesn't happen when plugged in. Vela warns you.
- **Closing the lid** still puts the laptop to sleep. Vela stops it from falling asleep on its own, not from being put to sleep.
- **GNOME** doesn't show icons next to the clock without the
  [AppIndicator](https://extensions.gnome.org/extension/615/appindicator-support/) extension. Ubuntu already includes it.
- **Wayland** doesn't let apps choose where their window appears or set system-wide shortcuts. Everything else works the same.
- **The interface is in Spanish.** Other languages will come later.

> **Version 0.1.** Tested by hand on Windows 11 ARM64. On macOS and Linux it passes the automated tests, which really open it, but we
> haven't used it daily yet. If something breaks, [tell us](../../issues).

## How it works

Vela doesn't move the mouse or fake key presses. It asks the system not to sleep, using what each one provides for that:

| | What it uses | How to check |
|---|---|---|
| Windows | `PowerSetRequest` | `powercfg /requests` (as administrator) |
| macOS | `IOPMAssertionCreateWithName` | `pmset -g assertions` |
| Linux | the desktop's own service (GNOME, KDE, Xfce) or, failing that, `systemd-logind` | `systemd-inhibit --list` |

If Vela crashes, the system drops the request by itself, so nothing stays awake by mistake.

The panel is drawn by its own code, with no browser inside and no graphics card. That's why it looks the same on all three systems and
uses so little: measured on Windows, about 20 MB of memory, of which 3 to 6 are its own and the rest are system libraries.

## License

[MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), whichever you prefer. What it uses from others is listed in
[LICENCIAS.md](LICENCIAS.md).

<div align="center"><br>Made by <a href="https://github.com/SifG22-Team">SifG22</a> · support@sifg.net</div>
