<h1 align="center">Smooth Extended</h1>
<p align="center">Smooth, the shell for Windows 11 with a floating bar of glass islands, and a closer look at what your computer is doing.</p>
<p align="center"><a href="https://github.com/Agomy/smooth-extended/releases/latest">Download</a> · <a href="CHANGELOG.md">What is new</a> · <a href="https://github.com/fursonek/smooth">The original Smooth</a></p>

![Dark theme: the panels of the processor, the graphics card, the network and the memory above the bar](docs/images/extended/panels-dark.jpg)

This is a fork of [Smooth](https://github.com/fursonek/smooth) by fursonek and the many people who helped, who made nearly everything you see here. It
is built on version 0.7.2 of the original, adds the things below, follows the releases of the original, and brings its own updates. If something is
wrong here, please check that it also happens in the original before you report it there.

## What this fork adds

**Light that follows the song.** It runs around the pill while the music plays and closes the ring at the end, in the colours of the cover.

<p align="center"><picture><source media="(prefers-reduced-motion: reduce)" srcset="docs/images/extended/music-still.jpg"><img src="docs/images/extended/music.webp" alt="Light runs around the pill as the song goes on, then the next song begins in a colour of its own"></picture></p>

**Nothing new gets lost.** A notification shows in the pill for a moment. Then light by the clock stays until you have looked at what is new, in the
colours of the programs that sent something.

<p align="center"><picture><source media="(prefers-reduced-motion: reduce)" srcset="docs/images/extended/notes-still.jpg"><img src="docs/images/extended/notes.webp" alt="Two notifications come in one after the other, and light by the clock stays until the pointer goes there"></picture></p>

**Three shapes for the bar.** Pills, one joined piece, or a taskbar from one side of the screen to the other, at any edge. Choose under
*Settings → Bar → Shape*, for all screens or for each one.

<p align="center"><picture><source media="(prefers-reduced-motion: reduce)" srcset="docs/images/extended/shapes-still.jpg"><img src="docs/images/extended/shapes.webp" alt="The bar goes from pills to one joined piece to a taskbar"></picture></p>

**Room for more apps.** When they do not all fit, point at the small pictures at the end of the row, and it opens out where it is.

<p align="center"><picture><source media="(prefers-reduced-motion: reduce)" srcset="docs/images/extended/apps-still.jpg"><img src="docs/images/extended/apps.webp" alt="The pointer goes to the last place of the row, and the apps that did not fit come out"></picture></p>

**Who makes that sound?** Light below an app shows that it can be heard, in the colour of its icon, and grey while it is muted. Short tones do not
count.

<p align="center"><picture><source media="(prefers-reduced-motion: reduce)" srcset="docs/images/extended/sounds-still.jpg"><img src="docs/images/extended/sounds.webp" alt="Light comes up below two apps that play something, and one turns grey while it is muted"></picture></p>

**How many are waiting?** What an app counts, such as unread messages, glows around its icon: one notch for each, and from six on a whole line. The
icon itself stays free, and the number is there when you point at it.

<p align="center"><picture><source media="(prefers-reduced-motion: reduce)" srcset="docs/images/extended/counts-still.jpg"><img src="docs/images/extended/counts.webp" alt="Notches of light come up around the icon of a mail app one after the other, become a whole line and go away"></picture></p>

**A deck of players.** When several programs have something to play, their cards lie on top of each other. Turn them with the wheel.

<p align="center"><picture><source media="(prefers-reduced-motion: reduce)" srcset="docs/images/extended/cards-still.jpg"><img src="docs/images/extended/cards.webp" alt="The cards of three players turn one after the other"></picture></p>

### And there is more

- **Notifications you can answer:** point at one in the pill, and a card opens with the whole text and the buttons of its app, and with a field for a
  reply where there is one. Reminders wait until you have done something about them. If you like, apps that come without a sound get one.
- **One light for everything:** bars, sliders and rings glow the same way all over Smooth. Without transparency, in high contrast and while power is
  saved they are plain.
- **Dashboard:** one screen with everything Smooth measures: every thread of the processor, the graphics card, memory, disks and network, the last
  5, 15 or 60 minutes of each, the programs that use the most, and the batteries of your devices. Open it with the arrows at the top of one of those
  panels, or type “Dashboard” into the search. With *Settings → General → Record for the dashboard all the time* it knows the last hour as soon as it
  opens, also that of a game.
- **Too much is easy to see:** amber from 80% and red from 90%, on the bar, in the panels and on the dashboard, and in °C for the graphics card. In the
  curves of the dashboard only the part above is coloured, so you see when it was.
- **Processor:** every core has its own graph, with a line for each of its threads. The list says which program has a thread that cannot go any
  faster, even while the processor as a whole looks bored. Point at a program on the dashboard for its three busiest threads.
- **Memory:** a bar shows in colours which programs take it.
- **Disks and network:** the panels show how fast each drive reads and writes, and the programs that move the most data.
- **What takes up the space?** One click at a drive opens a page of its own: the folders as a list and as glass tiles as large as what is in them, and
  its 2000 largest files, by kind, age or name. It needs no rights of an administrator and looks only when you ask. The last result is there at once
  the next time, while a new one is on its way. What you do not need goes to the Recycle Bin, after a question, never away for good,
  and what Windows or a program needs stays.
- **Lists you can use:** click a program to bring its window forward. Right-click to close it, to find its file, or to end it.
- **Batteries:** an island for those of mice, headsets and other devices, by Bluetooth or behind one of Logitech's receivers, without G HUB. The panel
  has the last seven days of each and says about how long it will still last. While one is being charged, light runs along its ring, and you see about
  how long it takes until it is full. Turn on *Devices* under *Settings → Islands*.
- **Tabs of Explorer:** point at the icon of Explorer, and a window with several tabs is a stack. Point at that for a strip and a picture of each tab. A
  click leads right to it, and it can be closed there, too.
- **Each screen as you like it:** the shape, the distance from the edge, the background, the space that is kept for the bar, the open apps and how much
  the meters show can differ from screen to screen. Choose one with *Settings for* at the top of the pages *Bar* and *Islands*.
- **Notification area:** the menus of programs such as Steam and G HUB open where they should.
- **Less work for the processor:** *Settings → Appearance → Use less processor time* halves what Smooth needs while music plays, and nothing disappears for it.

![The dashboard: every thread of the processor, with the busiest threads of one program, the graphics card, memory, disks, network and the batteries of devices](docs/images/extended/dashboard.jpg)

![What takes up the space: the folders of a drive as a list and as glass tiles](docs/images/extended/space.jpg)

![The batteries of three devices over seven days, and the settings of the bar for one screen alone](docs/images/extended/own.jpg)

![Light theme: the same panels](docs/images/extended/panels-light.jpg)

**Going back to the original:** turn the island for devices off first. The original does not know it and would put your islands back in their first order.

## Smooth itself

Smooth takes the place of the taskbar, the Start menu, Alt+Tab and the quick settings. It is one native program
written in Rust, drawn by the compositor that Windows itself uses. No browser engine, no background service, no account.

> **State: 0.7, early.** It runs, and it is careful with your taskbar, but it is young, so expect
> rough edges. `smooth --try` starts it next to the normal taskbar and changes nothing.

![Quick settings, home panel with a deck of music cards, and Start above the bar](docs/images/extended/overview.jpg)

The people who build the original are on [Discord](https://discord.gg/ypYdthMUR6).

## What it does

**The bar** has one island per thing: apps, date and weather, memory, processor, graphics card, disks, network, AI plan
limits, GitHub activity, screen time, wallpaper. Drag islands and apps to reorder them, within the middle of the bar or to one of its
ends, or put them all on one strip of glass from side to side. Icons grow under the pointer, windows show live previews
that can be dragged to where the window should go, a program that wants you turns amber. It appears on every screen, at
the bottom, at the top or upright at one of the sides. It can hide by itself, always or only while a window reaches it:
touch the edge of the screen and it comes out from under the pointer, spreading to both sides. If you like, it also comes out
when a program wants you.

Hover over a player on the bar to play, pause or skip tracks from its window preview. Smooth shows the controls the
player offers to Windows when it can match the app to a single media session. Turn off *Settings → Home panel → Music*
to hide these controls.

**It answers to the touch.** Icons give way when pressed and hop when they open something, until its window is there. Buttons
light up from the point of the click, islands rise to meet the pointer. There is a calm style without the bounces, and
three speeds.

**The pill** in the middle shows what matters now: the music with a live sound wave, a running timer, the next event, a
notification, a volume change, a microphone or camera in use, a login code to copy. Click it and it becomes the home panel:

- player with seeking, a volume of its own and, if you switch them on, the words of the song; timer, stopwatch and focus mode;
- stash: the last things you copied, and files you dropped on the pill, ready to be dragged out again into any program;
- to-do list, notifications, calendar. “Dentist at 3 pm tomorrow” is enough to add an event. The pill can remind you a few
  minutes before one, and when it is a video call, a click joins it. The days of a second calendar can stand below those of the
  month: the Persian, Islamic or Hebrew one, or the lunar one of China, Vietnam or Korea. The first three can also count the months.

**What you copied** opens with <kbd>Win</kbd>+<kbd>V</kbd>: texts, links, colours, files, and pictures you can actually see.
Type to search, arrows to choose, and <kbd>Enter</kbd> puts it right where you were typing. What you use often can be kept for good.
The text in a picture can be copied, and a link becomes a QR code for your phone. How many things stay, and for how long, is up to you.

**A screenshot** flies into the pill and waits there for a few seconds. Drag it straight into a chat or a folder, or point at it for a
closer look and draw on it. If you do nothing, it goes away by itself, and is in the list if you need it later.
A finished download can wait there in the same way, if you switch that on under *Settings → Notifications*.

**Start and search** open with the Windows key: apps, Steam games, programs on your desktop, settings, the tools of Windows such as
the Device Manager, files, sums (`today + 90` too), a few words with a meaning of their own (`timer 10`, `yt lo-fi`, `gh rust`), and the web. A right click on an app pins it, runs it as administrator, shows where
its file is, or uninstalls it. One slip of the fingers does no harm, nor does Russian typed on the English layout or the other way round.
What you chose for the same letters before comes first. Pinned apps can be dragged into order, and onto one another to make a folder.
Below them are all apps, as tiles or as a list with letters. Start opens out of the pill, at its button or in the middle of the screen, and the web is
searched with the engine you like, or with an address of your own.

**Alt+Tab** shows live windows. Type to filter, press a number to jump, Delete or Ctrl+W to close.

**On a touch screen** a tap is a click, a finger that rests opens the menu, and lists scroll with it and go on when they are pushed.
Tapping a text field calls the keyboard of Windows, and the bar and its panels move above it.

**AI plan limits** of all your accounts are one small mark on the bar, a ring for each that empties as the plan is used,
quiet until little is left. A click shows how much of every limit is left, when it starts over, and whether it will last at
this pace. Those who want more on the bar can have a ring with the symbol of the service for each account, numbers, names, and the session together
with the week. With many accounts the panel can put those of one service together. The numbers come from what other programs keep on your computer: [T3 Code](https://github.com/pingdotgg/t3code)
(every account you use in it, also when it works in WSL), the Claude app, Claude Code, Codex, Orca, or [any file or address of your own](#limits-from-anywhere).

**Agents.** If you let several of them work in T3 Code, the pill can tell you when one is done, has a question or needs your
permission, and a click opens that thread. Sessions of GitHub Copilot, in its app or in a terminal, and those of OpenCode or OpenChamber can do the same. Off until you switch it on
under *Notifications*.

**Quick settings** hold Wi-Fi, Bluetooth with the batteries of your devices, sound output, a volume for every app, brightness
(external monitors too), power mode, colour picker, night light, and the icons other programs keep in the notification area.
The tiles can be chosen and put in order under *Settings → Quick settings*, where more of them wait: dark mode, airplane mode,
hotspot, VPN, battery saver, muting the microphones, and what a second screen shows, as with <kbd>Win</kbd>+<kbd>P</kbd>.
While a USB stick, a card or an external disk is plugged in, it has a line there to open or eject it.

**The language of the keyboard** stands next to them as soon as you have more than one: a click opens the list, the wheel
goes to the next. The clock can have seconds and other dates, the batteries of your Bluetooth devices can be small rings, and what
you do not need can be hidden, all under *Settings → Islands*.

Colours follow the wallpaper. There is a dark and a light theme, keyboard control everywhere, names and values for screen readers,
and no movement when Windows is told to show no animations, or when you switch them off in Smooth alone.
While Windows saves energy, Smooth does too: calmer, with glass made from the wallpaper and nothing that keeps moving.
If you use a contrast theme in Windows, Smooth takes on its colours, with plain backgrounds instead of glass and outlines around cards,
buttons and fields.

**Languages:** English, Bahasa Indonesia, Català, Čeština, Dansk, Deutsch, Eesti, Español, Français, Hrvatski, Italiano, Latviešu, Lietuvių,
Magyar, Nederlands, Norsk bokmål, Polski, Português, Română, Slovenčina, Slovenščina, Srpski, Suomi, Svenska, Tiếng Việt, Türkçe, Ελληνικά,
Български, Қазақша, Русский, Українська, العربية, فارسی, हिन्दी, বাংলা, ไทย, 日本語, 简体中文, 繁體中文 and 한국어. Arabic and Persian turn the layout around,
from right to left. Smooth follows the display language of Windows, or the one you choose under *Settings → General*. A better word or another
language is [a small change](CONTRIBUTING.md#languages).

| Keys | |
|---|---|
| <kbd>Win</kbd> or <kbd>Ctrl</kbd>+<kbd>Esc</kbd> | Start and search; <kbd>→</kbd> at the end of what you typed reaches the buttons of the chosen result |
| <kbd>Win</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | that app on the bar; with <kbd>Shift</kbd> a new window |
| <kbd>Win</kbd>+<kbd>A</kbd> | quick settings |
| <kbd>Win</kbd>+<kbd>X</kbd>, or a right click on Start | the tools of Windows, a terminal, and shutting down |
| <kbd>Win</kbd>+<kbd>N</kbd> | notifications in the home panel |
| <kbd>Win</kbd>+<kbd>Ctrl</kbd>+<kbd>V</kbd> | volume of each app, and where the sound goes |
| <kbd>Win</kbd>+<kbd>B</kbd> | focus the first notification-area icon in quick settings, or behind the arrow of the tray icons. Use the arrows to choose one and <kbd>Shift</kbd>+<kbd>F10</kbd> or the Menu key to open its menu |
| <kbd>Win</kbd>+<kbd>V</kbd> | what you copied; <kbd>Ctrl</kbd>+<kbd>Enter</kbd> copies it without pasting, <kbd>Ctrl</kbd>+<kbd>P</kbd> keeps it, <kbd>Ctrl</kbd>+<kbd>Tab</kbd> shows only pictures, texts or files |
| <kbd>Alt</kbd>+<kbd>Tab</kbd> | windows |
| wheel over the pill or the status | volume. *Settings → Bar → Mouse wheel over the bar* makes it switch virtual desktops instead, over every island |
| middle click on an app | new window by default. Turn on *Settings → Apps and windows → Middle-click to close an app* to close all its windows instead |
| drag a pinned app in Start | put it where you like; dropped on another app it makes a folder. <kbd>Ctrl</kbd> with an arrow does the same without a mouse |
| <kbd>Shift</kbd>+click on an app | new window |
| wheel over an app | goes through its windows or changes its volume, once *Settings → Apps and windows → Scrolling over an app* says so |
| click on an app with several windows | the next one. *Settings → Apps and windows → Several windows of an app* can show all of them instead, or give each an icon |
| drag a window's preview | move the window there, also to another screen; <kbd>Esc</kbd> puts it back |
| drop a file on an app | the app opens it. Wait instead, and its window comes forward, or its windows to choose from; over *Show desktop* the desktop does |
| drop a program or a shortcut between the apps | it is pinned there |
| right click | menu; <kbd>Shift</kbd>+right click on a notification-area icon to pin it, unpin it or end its program |
| <kbd>Shift</kbd>+*Restart* | restart into the recovery options of Windows |

Each of these can be handed back to Windows in the settings.

Turn on *Settings → Bar → Floating panels* to open Start, search, quick settings and other panels above the bar without moving its icons.
If the bar is at the top, panels open below it. Turn the switch off to let the islands expand again.

To show the bar on the main monitor alone, turn off *Settings → Bar → On every screen*. With a bar on every screen, *Open apps* below it chooses
whether each shows all open apps or only those with a window on that screen. With several monitors, *Settings for* at the top of the pages *Bar*
and *Islands* chooses one of them: whether it has a bar, when that hides, and which islands are left out there.

Turn on *Settings → Islands → Show desktop* for a button in the corner that works like <kbd>Win</kbd>+<kbd>D</kbd>.
Click it to show the desktop and click again to bring your windows back. Drag it along the bar to move it.

*Settings → Islands → Virtual desktops* shows them as dots or numbers. Click one to go there, or the one you are on for Task View. The wheel
goes to the next, and a right click opens a menu to add or close one.

If an open window is missing from the bar and Alt+Tab, look under *Settings → Apps and windows → Always show*. Apps that ask to be left out are listed
there, and so are overlays that let clicks through. Switch one on to see its windows.

To keep a notification-area icon on the bar, open quick settings and drag it there, or choose *Pin icons* beside *In the background*.
You can also use *Settings → Islands → Tray icons*, where icons you never need can be hidden. Pinned icons appear together while their
apps are running. Drag them to change their order or to take one off the bar, and the rim of the group to move it. When space runs out,
select the count to see the rest in quick settings. If a click on an app that only runs in the notification area starts a second one, choose
*Open by its tray icon* in its menu on the bar. Switch on *An arrow for the other tray icons* there to open all that are not pinned
in a small panel at the bar instead.

If a message shows twice, as a banner of Windows and in the pill, choose one of them under *Settings → Notifications*. To keep the pill,
switch on *Hide the banners of Windows*. To keep the banners, set *Show new ones* to *Off*. If you turn off the banners of an app in Windows itself,
leave its notifications in the notification center on: Smooth reads them there.

The sound of a notification comes from Windows. If you hear none with some of them, their app has asked for that: switch on *Sound for silent ones too* on the same page.
When several come within a few seconds, Windows plays the next sound only when the banner before it is over, also while Smooth hides that.

A small arrow at a message means that it has buttons. Point at it in the pill, or select the arrow in the home panel, to press them or to write a reply.
Smooth only shows buttons it can press: some apps listen to nothing but the banner of Windows. A reminder you put off comes back while Smooth is running,
or at its next start.

A right click on a message, in the pill or in the home panel, keeps its app quiet from then on. If it only said that a window or an icon flashes, that
alone can be ignored. *Settings → Notifications* lists both.

## Your taskbar always comes back

Replacing a part of the system is only acceptable if it can never leave you without one.

- What the taskbar was like is written down **before** it is hidden.
- A second, tiny process waits for the first. When Smooth quits, crashes or is killed, even together with its process tree, that one
  puts the taskbar back. After a crash it also starts Smooth again, unless it had been running for less than a minute.
- No system file is touched, nothing is injected into other programs, no administrator rights are needed.
- If all else fails: `smooth --restore`.

## Getting it

Download `smooth.exe` from the [latest release](https://github.com/Agomy/smooth-extended/releases/latest), or `smooth-arm64.exe` for a PC with
an ARM processor. It is one file:

```
smooth.exe --try        beside the Windows taskbar, no keys taken
smooth.exe              the real thing
smooth.exe --install    copies it to your programs, with a shortcut
```

The last one is also a button under *Settings → General* while Smooth is not installed.

The file is not signed, so Windows may warn about it the first time. To build it yourself, get [Rust](https://rustup.rs) and the
Visual Studio C++ build tools, and run `cargo build --release`; the program is then in `target\release`.

**If Microsoft Defender calls it a trojan**, first check that your file is the published one. In PowerShell, this should print the sum
that the [release page](https://github.com/Agomy/smooth-extended/releases) shows next to the file:

```
(Get-FileHash .\smooth.exe -Algorithm SHA256).Hash
```

If it differs, do not run the file. If it is the same, you have the published file, and Microsoft can look at it again: send it as
a [suspected false alarm](https://www.microsoft.com/wdsi/filesubmission), with the name Defender gave. Names that end in `!ml` come from
machine learning and not from a known virus, but only Microsoft can take the detection back. Please leave Defender switched on.

Each release also carries a proof that GitHub built it from this source:
`gh attestation verify smooth.exe -R Agomy/smooth-extended`.

`--quit` ends it, and `--uninstall` (or *Installed apps* in Windows) removes it, with everything it added elsewhere. Settings, to-dos and the rest live in
`%LOCALAPPDATA%\Smooth`; `config.toml` can be edited by hand, and a change counts as soon as the file is saved. They are only deleted if you say so.
*Settings → Privacy* writes the settings into a file for another PC, and reads them from one.

Needs Windows 11, on x64 or ARM64. It is made on build 26300 and used on others.

**Updates** come from inside. When there is a new version, the pill says so; a click shows what is new, and *Update now* brings
it. Smooth is back within a second or two, with the timer still running. If the new version does not start, the old one takes its place
again. Nothing is installed without that click, and *Settings → About* has a switch to stop looking.

## What it costs

Measured by the original project with Smooth 0.7, without what this fork adds: release build, Ryzen 7 9800X3D, Radeon RX 7900 XTX, Windows 11 build 26300, December 2026:

| | |
|---|---|
| Program file | 4 MB, nothing beside it |
| From starting it to seeing the bar | 120–150 ms |
| Private memory, one 1080p screen | 20 MB; 44 MB after Start has shown its apps |
| Private memory, three screens | 26 MB |
| Processor while nothing is touched | 0.2–0.4 % of one core (of sixteen), with the memory, processor and disk islands on |
| The guard process | under 1 MB |

The interface sleeps between events, and the compositor moves things at the refresh rate of each screen without it. Processor
time at rest comes from reading the load for the islands every two seconds, and from the sound wave while music plays.

This fork, with bars on two screens and all islands for the load on another PC: 0.4 % of one core, 1.9 % while music plays, and 1.1 % with
*Use less processor time*. The dashboard needs more while it is open, as it draws many curves.

## Privacy

There is no telemetry and no account. One thing is on from the start, and can be switched off under *Settings → About*: a few times a
day Smooth asks GitHub whether there is a new version. GitHub sees what it sees of every visitor, an address and the name of the program. Everything
else talks to the network only once you switch it on:

| | |
|---|---|
| New versions | nothing about you or your computer, to [GitHub](https://github.com/Agomy/smooth-extended/releases) |
| Weather, and the air if you ask for it | what you type to find your town, then its coordinates (or those of where you are, to about a kilometre, if you choose that), to [Open-Meteo](https://open-meteo.com) |
| GitHub activity | your public contributions page, once you enter a user name |
| Calendars | the `.ics` addresses you add |
| Lyrics | title and artist of each song you play, once, to [LRCLIB](https://lrclib.net) |
| AI plan limits | the `https://` addresses you add, if any; Claude Code and Codex ask their own makers when you let Smooth start them |

Login codes are found by looking at notifications on your computer, stay there, and are never written to the disk unless you
pin one. The clipboard list, pictures included, is a folder on your computer and nothing else, encrypted for your Windows account; a picture
you drag out or open is an ordinary file from then on. The list can be switched off, and
leaves out what password managers mark as private, and text that looks like an access key. AI plan limits come from files T3 Code, the Claude app, Codex and, if you
switch it on, Orca keep on your computer and from the status line of Claude Code, which you can connect and disconnect in the settings. If you allow it there, Smooth
also starts Claude Code and Codex now and then, hidden, to ask them how much is left. They use their own sign-in; Smooth never signs in anywhere,
and never reads the keys of another program. What takes up the space on a drive, with the
names of its folders and largest files, is kept until the next search, encrypted for your Windows account like the clipboard list. The pictures of people in notifications come from the list of notifications Windows keeps, which
is only read while the home panel, the pill or login codes need it.

A program in the place of the taskbar sees more than most. None of this leaves your computer:

- **Keys.** To answer <kbd>Win</kbd>, <kbd>Alt</kbd>+<kbd>Tab</kbd>, <kbd>Win</kbd>+<kbd>V</kbd> and the volume keys before Windows does, every key passes through
  [a hook](crates/platform/src/keys.rs), which some virus scanners warn about. It knows which keys are down, picks out its shortcuts and lets the rest through;
  only while the window switcher is open it takes what you type there. It is gone once the Windows key, Alt+Tab, the volume keys, Win+V and *Small changes*
  are switched off. The colour picker has one of its own while you choose.
- **Sound.** While the wave of the music is on the screen, Smooth measures what the speakers play. Nothing is kept but the height of nine bars. It never
  records a microphone or a camera, and only asks Windows which programs do.
- **Screen.** Windows draws the previews of windows itself, without giving Smooth the pictures. Only the colour picker looks at the screen, at the one point
  under the pointer.
- **Files of others.** The list of notifications of Windows, the recent files, the names of new downloads if you want to be told, the lists of games of Steam, and
  what T3 Code, the Claude app, Codex, Copilot, OpenCode and Orca keep about limits and sessions. Changed are only the status line of Claude Code when you connect it, with a copy of the old
  file beside it, and the shortcut to a recent file that you take off the list.

## Several accounts of Claude Code

If you keep them apart with `CLAUDE_CONFIG_DIR`, each account shows up on its own, named after its folder: `.claude-work` is *Claude work*.
Smooth connects one folder by itself. For the others, copy the `statusLine` part of that `settings.json` into theirs. Claude Code inside
WSL can use the same command, with the path of Linux and `WSLENV=CLAUDE_CONFIG_DIR` in front of it.

## Limits from anywhere

*Settings → AI limits → Something else* takes the path of a JSON file or an `https://` address. Whatever can write this
can put a limit on the bar:

```json
{
  "name": "Budget",
  "windows": [{ "label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200 }]
}
```

`used` is a percentage unless there is an `of`. `resets_at` is a date or Unix seconds, `minutes` is how long the limit runs; both
may be left out. For several accounts, give a list of these, or `{"accounts": [...]}`. The file is read again as soon as it changes, an address every five minutes.

Where you pay by use there is no share, only what is left. Give that instead, or next to the windows:

```json
[
  { "name": "API", "balance": 12.40, "currency": "USD" },
  { "name": "Work", "maker": "Claude", "windows": [{ "label": "Spending", "used": 250, "of": 1000, "currency": "USD" }] }
]
```

`currency` is a code of three letters, or a word such as `credits`. `maker` names the service an account belongs to, so that accounts of one
service stand together. What [DeepSeek](https://api-docs.deepseek.com/api/get-user-balance/) and
[OpenRouter](https://openrouter.ai/docs/api/api-reference/credits/get-remaining-credits) answer to a question for the balance is understood as
it is: a script that asks them every now and then and saves the answer is enough. The key stays with that script; Smooth has no place for one,
and it does not belong into an address either. What `agy usage --json` of Antigravity prints is understood in the same way. Smooth does not start
that one, because Google does not want other programs to.

## Known limits

- Virtual desktops and Win+Tab stay with Windows. The island for them presses its shortcuts, which does nothing while a program that runs as
  administrator is in front.
- Night light has no public interface. Its tile switches it as long as Windows writes it down the way it does today, and
  otherwise opens the page Windows has for it. Casting has none either, so that tile always opens the page.
- While a program that runs as administrator is in front, Windows keeps its keys from normal programs, and some games do the same. The Start
  menu of Windows may be seen there for a moment before the one of Smooth takes its place, and Alt+Tab is the one of Windows.
- Some parts have only been tested with made-up data, because the computer they were written on does not have the hardware:
  battery, laptop brightness, joining a Wi-Fi network.
- Touch screens have been tried on one computer only. Not tried at all: input method editors, games in exclusive full screen.

## The code

| | |
|---|---|
| [`crates/motion`](crates/motion) | springs that can be interrupted at any moment |
| [`crates/shapes`](crates/shapes) | colours, palettes from a wallpaper, rectangles |
| [`crates/compose`](crates/compose) | glass, shadows, text and springs on the Windows compositor |
| [`crates/core`](crates/core) | everything decided without asking Windows; fully unit-tested |
| [`crates/platform`](crates/platform) | windows, sound, media, notifications, network, taskbar |
| [`crates/shell`](crates/shell) | the program |

[docs/DESIGN.md](docs/DESIGN.md) explains how it works and why. [CONTRIBUTING.md](CONTRIBUTING.md) says how to change it.
The pictures above are drawn by the program itself, with made-up data: see [`make.py`](docs/images/extended/make.py). For the moving ones,
[`move.py`](docs/images/extended/move.py) puts such parts together, with the springs and the light of the program.

## Licence

The program is free software under the [GNU GPL, version 3](LICENSE). `motion`, `shapes` and `compose` can be used in anything, under
MIT or Apache 2.0. Weather data by [Open-Meteo](https://open-meteo.com), CC BY 4.0.

Smooth is an independent project, not affiliated with or endorsed by Microsoft. Windows is a trademark of Microsoft.
