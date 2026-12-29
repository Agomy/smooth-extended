# How Smooth works

This is the map: what the parts are, which rules hold them together, and the reasons that cannot be read from the code.

## Rules

1. **The taskbar can always be brought back.** Everything that touches it is written so that the program may die on the next line.
2. **Nothing runs when nothing happens.** The program sleeps in `GetMessageW`. There are no frames, no polling for things that can
   announce themselves, and what must be polled (processor load, for example) is polled only while it is on screen.
3. **What moves is moved by the compositor.** The program says where things should end up; Windows' own compositor gets them
   there, on its own thread and at the refresh rate of each screen. A busy program does not make a movement stutter.
4. **What can be decided without Windows is decided in `core`** and has tests.
5. **No guest code in other programs.** No injection, no hooks inside other processes, no changed system files.

## Crates

```
motion   springs; no dependencies            ┐
shapes   colours, palettes, rectangles       ├ MIT or Apache-2.0, usable on their own
compose  glass, text, small moving parts     ┘
core     settings, dates, search, parsers, which button belongs to which window
platform windows, keys, sound, media, network, notifications, taskbar, tray
shell    state, views, input, and the loop that ties them together
```

`compose` knows nothing about the shell, `platform` draws nothing, and `core` has no Windows in it.

## One screen

Each monitor has a pair of windows covering all of it:

- the **showing** window has no redirection bitmap, holds the tree of visuals and lets every click through;
- the **input** window is invisible and has a region cut to the islands and panels, so clicks elsewhere reach whatever is below.

One pair per screen, however many islands there are, is what makes a pill able to grow into a panel without any window being
resized. With *Floating panels* enabled, the same pair draws the panel separately and leaves the islands in place.
Neither window ever takes part in Alt+Tab, Win+Tab or “show desktop”.

Above the painted content come live window pictures from the window manager (`compose/thumbs.rs`).

## Glass

A `Glass` is a backdrop, a tint, a rim, a shadow and content. All of them are tied by expressions to **five numbers in one property
set**: x, y, width, height, corner radius. The springs run on those numbers. The parts cannot drift apart while the shape
changes, because none of them has a size of its own.

Three backdrops: *live* (blurred windows behind, from the host backdrop brush), *wallpaper* (a blurred picture painted once, the
cheapest that still looks like glass) and *solid* (also used when Windows is told to show no transparency).

The live backdrop shows what is behind the *window*, never the glass below in the same window. So a menu, which opens over panels, has a second
blur between backdrop and tint that takes care of those (`Glass::over`).

When the bar is *joined*, one larger `Glass` without content, the plate, lies behind the row. The islands stay what they are, with their own content,
clicks and springs, but turn *bare*: their backdrop, tint, rim and shadow fade out and a thin seam appears. An island gets its glass back while it is
dragged out of the row, while it is taller than the row (the pill for a notification, any island as a panel), and when the pill comes out alone.
The plate stays as high as it is behind all that. What grows out of the row *stands* on it (`Glass::stand`): its corners there are straight, except at
a round end of the plate. The plate and the islands ride on carriers that all move alike, so it leaves as one piece.
The *full* form is the same with a plate that is as wide as the screen. Only the order of the islands counts there as well, and the row stays in
the middle, so dragging means the same in every form.

When a row is too wide for its screen, that screen turns *compact* by itself (`Ctx::compact`) before an island is left out. It goes back once there is
a little more room than it needs, so that the title of a song does not make the curves come and go.

## Movement

`motion` describes springs by angular frequency and damping, and keeps an exact model of each one that runs. When a movement is
interrupted, the model supplies the position and the velocity at that moment and the next spring starts from there. This avoids asking
the compositor, whose answer would be a frame old.

Measured, because the documentation says otherwise: what the Windows spring animation calls `Period` is `1/ω`, not the time of one
oscillation.

Three things move on layers of their own, so that they never have to know about each other:

- An island sits in a *carrier* (`compose/play.rs`) that takes it over the edge of the screen and back. All islands set out from the pointer: the delay grows
  with the distance to it, and what is close starts smaller and is damped less, so it swings further. That is why the bar looks fullest where the
  pointer is. A carrier that is called back halfway turns around where it is.
- An app icon is two visuals. The outer one glides along the bar and grows under the pointer, by an expression; the inner one is squashed by a click
  and hops.
- The highlight of a button is squeezed, and a round light clipped to the button spreads from the click. It is thrown away afterwards.

To put a moving value somewhere *at once*, start an animation of a millisecond (`glass::put`). Stopping the old one and setting the value looks right
and is wrong now and then: the compositor skips a value it believes to be there already, and does not know where an animation has left it.
For the same reason a spring from a value to the same value is not started at all.

If Windows is set to show no animations, values jump and only short fades remain.

## Painting

A view is a function `fn(&mut Ui)`. It draws itself and, in the same pass, records what it is made of: clickable spots with their action and
accessible name, and things that must move (progress, wave, caret, running text). The record is then used for hit
testing, keyboard focus, hover frames and screen readers. There is no tree of widgets that could disagree with the picture.

Everything that changes has a topic (a bit). A message sets bits, and a surface repaints if it cares about one of them. Long lists are
painted in strips, only near what is visible.

Direct2D draws into composition surfaces. The device is WARP, Windows' software rasteriser: the pictures are small and
rarely change, and on the computer this was written on the driver of a hardware device alone took the program from 31 to 110 MB. The blur, the springs and the blending are done by
the compositor on the graphics card either way. The device can be lost at any time, so everything on it can be rebuilt.

The dashboard is the exception. Two million pixels a second kept WARP's threads busier than everything else together, so while it is open there is a
second device, on the graphics card (`Gfx::on_card`). It takes less than half the processor time and is gone when the dashboard is closed.

Icons are taken straight from the files they are in. The usual way, `IShellItemImageFactory`, leaves every icon it has touched in a list of the shell's, at
256×256 and for as long as the process lives, which made 48 MB for some 230 apps.
A program with no icon in its file is asked for the one its window shows.

Nearly all of the time an icon takes is spent in Windows: some 12 ms for a program, 20 ms for a store app. So those of all apps are loaded before
Start shows them. Whenever the list of apps has been read, whatever is missing is loaded, one at a time and after everything that is in sight.
That covers the start, new apps, icons that were not ready yet, and new versions of store apps. The icons of apps are never dropped to save memory.

## The loop

```
wait → window procedures write events into a queue → events and messages from
threads change the state and set topics → repaint what cares → publish names
for screen readers → wait
```

A window procedure only writes down what happened. Nothing re-enters the program halfway through a change, which is what makes one
mutable `App` possible without locks.

Four things learned the hard way:

- wait in `GetMessageW` with a timer, not in `MsgWaitForMultipleObjects`: the compositor sends out changes from inside `GetMessageW`;
- `GetMessageW` handles *sent* messages without returning, so an event written down there is followed by a posted one;
- the dispatcher queue controller must live as long as its thread;
- do not touch the compositor in a tick that changes nothing, because every touch makes it draw a frame.

Slow work (files, network, icons, sound, media) lives on other threads and answers with messages.

The processor's panel shows the load of each core, with a curve for each of its threads, and how much of the processor each program uses, but not which program is on which core. Only the
kernel's own log knows that, and it is for administrators. The core a thread would prefer says nothing: threads were there 1% of the time at most. And
Windows moves them around, a thread with a load of 30% over some ten cores in a second. What helps instead is whether a program has a thread that cannot
go any faster. For that all threads are read, which takes 8 ms for 9,500 of them, and only while the panel is open.

The network panel lists programs by a number that Windows keeps for each process to know what it costs the battery (`platform/traffic.rs`). It is not
documented, counts both ways together and TCP as well as UDP, leaves out what stays on the PC, and moves once a second, so the list shows the mean of three.
Downloads of 50 MB were counted as 49 to 51. The kernel's log would tell the two ways apart, but it is for administrators. Services that Smooth may not
open are under "Everything else". Reading all processes takes 18 ms, and only while the panel is open. A Windows that does not count gets no list.

The disk panel lists programs by the counters that Windows keeps of all their reading and writing (`platform/access.rs`). They come with one call for all processes,
in 8 ms, and include the cache, pipes and the network. What of it reached a disk is in the same place, but only for administrators. The speed of a drive
itself is exact, as it comes from its driver.

The batteries of devices come from two places (`platform/gear.rs`). Windows knows those of Bluetooth devices. Logitech's receivers are asked directly in HID++,
the language of their devices, of which `core/gear.rs` understands four ways to tell a level. Only questions are sent, never a setting, and each has a mark that keeps
its answer apart from those to G HUB, which may run as well. A device that refuses is off and leaves at once; one that is silent may be asleep and
keeps its last level for half an hour. All are asked every two minutes, when something is plugged in and when the panel opens, and not at all while the island is off.
An empty slot of a receiver is only known by its silence, so a look takes about two seconds, nearly all of it waiting.

Those looks also make the curves of the last seven days (`core/drain.rs`). Only a change is written, and how long a level has lasted only with the next one or
at the end. More than 15 minutes without a look is a gap. The time left comes from all discharges of those days: for what lies there ready all day the
nights count, for what is switched on to be used only the time it is on. A level that rises by 5 was charged, even if nobody saw it, and one worked out
from a voltage has to move by 2, as it flutters by 1.

The dashboard (`shell/dash.rs`) is a window like any other, not one that is always on top, and holds five or six surfaces with the same kind of page as a panel. It
never takes the keyboard, comes forward when it is clicked, and has nothing but its background behind the bar. Its glass lies on the blurred
desktop picture even if the bar shows what is behind it, because a video shining through would be hard to read over and work for the graphics card. While it can be seen, everything is
measured once a second and the lists of programs every other time, in a game every fourth. Under something in full screen nothing is measured. With 32 threads it takes 7% of one core.
Where its parts go for which screen is decided in `core/dash.rs`. It has no elements for screen readers yet.

The light around the pill that shows how far a song has got is a mask that is painted once and stretched like the shadow, with a gradient behind it
(`compose/glow.rs`). Its numbers live in the compositor, so nothing is painted while the song goes on: they are set again when the light would move by about a
pixel, every one to ten seconds, and not at all when the music is paused or the bar cannot be seen.

The same light lies around the end with the clock while there are notifications nobody has looked at. It stands still, so it costs nothing.
Windows does not say what was looked at, so `core/seen.rs` remembers it.

A wireless mouse sleeps after a few seconds and then does not answer, as if it were not there. Its last level stays for half an hour, and one
that was silent from the start is asked again as soon as somebody has touched something, or when the pointer comes to the bar (`gear::pause`).

Every player that Windows knows is followed, not only the one Windows would control, so turning the deck of music cards shows the next one at once.
Which card is in front is decided in `core/deck.rs`: the one that was picked, until it is silent and another begins to play, or else the choice of Windows.
The front card is a layer of its own. When another one comes, the old layer sinks and fades while the new one rises, and the rest of the panel stays as it is.
A player that does not answer, for its song and its cover together, holds up the others for two seconds at most, and is asked once more when it does. Browsers report one player however many tabs play.

The memory panel shows what programs really have in the memory, each without what it shares with others, as Task Manager does. What they have reserved is
often several times that and would not fit into a picture of the whole. All that belongs to no program of the list, Windows and its drivers included, is
“everything else”. A program keeps its colour as long as it is listed (`core/parts.rs`), and the colours can be told apart with red-green blindness too.

The graphics card is asked through the kernel's own statistics (`platform/gpu.rs`), which is what Task Manager reads. Its load is that of its busiest engine.
The performance counters would say the same, but take 8 MB and half a second to open, and count the memory of the compositor several times: 6 GB where
2.3 were in use altogether. One look takes 6 ms, the list of programs 18 ms, and both happen only while something shows them. Programs of an administrator
and those of Windows, the compositor among them, may not be read and are “everything else”. The island is off until it is switched on in the settings.

In all three lists a click brings the window of a program forward, and the right button closes or ends it. Unlike “End task” of an app button this means every
process of that file, windows or not, so it says how many there are and asks first. They are looked up again at that moment, because the number of a process
that has ended goes to another one. What lies in the folder of Windows is never offered, nor is Smooth itself (`can_end` in `core/tasks.rs`).
Explorer is always listed, being the desktop. A click opens a folder window if there is none, and it can be started anew, also after a question.

## Keys

The low-level keyboard hook has a thread to itself and only runs a small state machine (`platform/keys.rs`, tested key by key). If the hook did
not return within the time Windows allows, it would be removed without notice, so nothing else may happen there. The machine also compares
its idea of the held keys with the real one, since key releases disappear behind the lock screen and administrator prompts. And a release always
goes where its press went: if Windows saw Ctrl go down and not come up, it would stay down for every program.

Windows opens its own Start when Win is released and no other key came in between, so a key without a meaning is slipped in. While some games
run, even minimised, Windows takes no keys from other programs. That is tried out at every press of Win. If it fails, Windows never hears
that Win is down, and what it would have done with Win+E and the like is done by the shell (`Key::Native`). In a game only Win on its own and Alt+Tab
are taken, everything else stays with Windows.

Not everything that changes the volume is a key. A gesture on the touchpad goes straight to Explorer, which shows its bubble. When that window
appears and the volume changes at the same moment, the window is hidden and the pill speaks instead (`core/bubble.rs`). One without the other is
somebody else's business: a program that sets the volume by itself, or the brightness, which has the same window.

## Handing on the keyboard

Start needs the keyboard, so its window is the one in front when something is launched from it. Windows lets a program we start take over from there,
but takes that right back at the next key, and the release of Enter is one. A browser that is running already never had it. The new window would then
lie on top without the keyboard. So whoever starts something says so (`App::expect`), and the first window that is new, or that flashes because it may
not come forward, is brought to the front by us. If the keyboard has moved on in the meantime, nothing happens. If no window comes, the keyboard
goes back to where it was before Start.

## What was copied

`core/stash.rs` keeps the list, `shell/clips.rs` does everything with it. Pictures are saved the way they were copied, each in a folder
of its own, so that the file can have a name that says something wherever it is dragged to. The folder is named after the
picture, so the same one is never there twice. There is room for 60 pictures and 150 other things; what is kept for good does not count.

Pasting is a short wait rather than an action. The thing goes on the clipboard, the window from before gets the keyboard back, and Ctrl+V is only
pressed once that window has had it for a moment and *every key is up*. An Enter still held down would repeat in the other window, and in a chat that
sends the message. If the window does not come, or runs as administrator, it stays with copying, and the pill says so.

A picture counts as a screenshot if it comes from a program that takes them, or right after the keys for one. It then flies from
the pointer to its place in the pill. While the editor of the Snipping Tool is in front, each stroke copies the picture again;
only the last version is worth keeping, so it replaces the one before.

Windows runs a drag in a loop of its own until the button is let go. That loop has a thread for itself (`shell/take.rs`), which borrows the state of the
mouse from ours, or the bar would stand still for as long. Only copying is offered, so no program can take the file out of the list.
The picture on the pointer is ours: Windows draws one only over programs that ask for it, and none on the way there. It leans back from the way it
goes, and a screenshot that nobody took flies back into the pill.

## Taskbar

1. `hide` writes the current state of the taskbar to `taskbar.txt`, then sets it to hide itself and hides its windows. While the file
   exists there is something to put back.
2. The guard process waits for the main one to end, for whatever reason, and puts it back. It is started by an intermediate process that ends at once,
   so it does not belong to the process tree of the main one and “End process tree” does not reach it.
   If Explorer is down at that moment, the guard keeps trying for ten minutes.
3. If both die, the next start (or `smooth --restore`) finds the file.
4. If Explorer restarts, it broadcasts `TaskbarCreated`. The new taskbar is hidden again.

Whoever asks Explorer for something waits for its answer. That is what the thread `taskbar` is for: the interface only ever leaves a
request there and goes on, even if Explorer never answers. On the way out it waits two seconds, and leaves the rest to the guard.

The bar reserves its strip as an ordinary app bar, so maximised windows end above it. A bar that hides by itself reserves nothing.
When our tray host forwards an app bar message to Explorer, it re-allocates the shared `APPBARDATA` block for Explorer's process and
copies Explorer's updated rectangle back, so in-process, elevated, and third-party app bars work without spawning helper processes.

## Hiding

What a screen shows of the bar is one of four things (`Side` in `shell/overlay.rs`): all of it, only the pill, only a panel in the middle
of the screen, or nothing. A pure function decides, from whether the bar is unwanted there (a full-screen window, the setting, a window that
reaches it), whether the pointer called it back, whether something of it is open, and whether the pill has something to say.

- The islands are one row in the middle of the screen. A pill that comes out alone takes the middle itself, and slides to its place in the row
  if the rest of the bar follows.
- With nothing to show, the window is hidden too, so the system can hand the screen to a video or a game directly.
- The input window keeps a thread of two pixels along the edge. Touching it lights up the place at once, and 30 ms later the bar comes out
  from there. It leaves once the pointer is 80 units away.
- In a game, all of Smooth rests: nothing is measured, and no bar takes clicks. Only the batteries of devices are asked for as long as a bar is in sight. With `games.only_there` that is so only on the screen of the game.
  The keys belong to the game either way.
- What is full screen has the edge to itself, without the thread. A video has buttons down there, and in many games the pointer wanders about
  unseen while the mouse turns the view.
- The space between an island and the edge belongs to the island. The pointer that called the bar is right there, so it already points at something,
  and the edge is easy to hit.
- To notice windows that come close, Smooth listens to the end of every move, and to changes of place only from the thread of the window in
  front: listened to globally, they are reported for everything that moves, the pointer included. A look every two seconds catches the rest.

## Moving windows

A preview dragged out of the bar becomes a card of its own (`Overlay::haul`). It follows the pointer without a spring, on every
screen it touches, so between two screens each shows its part. The outline is where the window will go; no outline means that
letting go changes nothing: over the bar, over the place the preview came from, or on the same screen for a maximised window.

`wins::landing` works that out from the window as it is now, and `wins::move_to` does it. An ordinary window keeps its size,
corrected for the scale of the other screen, and its invisible edges do not count. A maximised one has to be restored first:
Windows keeps it on its screen otherwise. Everything is posted, never sent, so a program that hangs cannot take the bar with it.

The live picture is moved, not registered again, or it would blink with every step of the mouse.

## Notification-area icons

Programs send their icons to the window of class `Shell_TrayWnd`. Smooth has one of the same name in front of Explorer's, reads each request, and
passes it on unchanged, so Explorer stays up to date and takes over without a gap when Smooth ends. The layout of those requests is
not documented by Microsoft; the notes of the [ManagedShell](https://github.com/cairoshell/ManagedShell) project (Apache-2.0) were the source.
The parser accepts any bytes without panicking.

Programs that already run are asked for their icons with `TaskbarCreated`. If Explorer's window comes to the front just then, the answers go
to it alone, and asking all programs at once is what brings it there. So a second round follows after 5 seconds in which they are asked one by
one, 50 ms apart. Smooth looks every 50 ms who is in front meanwhile, every 2 seconds later, and at once when Explorer shows its taskbar.
Whenever Explorer was in front there is another round, at most every 10 seconds, only for programs without an icon.

Some programs look up where the window `Shell_TrayWnd` is and open their menu there, so ours has the place of the bar on the main screen,
though it is never shown.

A menu may belong to a helper of the program, as Steam's does, so windows of processes it has started count as its own unless they are on the
taskbar. A menu that is not always on top would be hidden by the bar, so the bar goes below it until it is gone. For a new ordinary window the
panel closes.

## Limits and faces

Plan limits are read, never asked for. `core/usage.rs` turns each source into the same accounts: the files T3 Code refreshes in
`~/.t3/caches` (only the limits; the rest of those files is left alone), the sessions Codex writes down, what Claude Code hands to its status
line, the history the Claude app keeps of its percentages (without when they start over; that is taken from another reading if one knows), and files or addresses in a format of our own. The same account from two sources is one account, with the newer numbers. An
account T3 Code has not refreshed for a day longer than the others is a leftover and is not shown. Numbers, bars and rings say what is left, unless the settings ask for what is used.

The agents of T3 Code come from its database, `userdata/statev2.sqlite`. It is opened read-only and only for the length of one query (3 ms on a
database of 1.2 GB), because T3 Code replaces the file when it tidies up, and only after its write-ahead log has changed. The query asks for
titles and states, never for messages. `core/agents.rs` decides what they mean, by the rules T3 Code applies itself. A database this does not
understand is the same as none.

Windows gives other programs the words of a notification but not its picture. That is in the original text, which Windows keeps in
`wpndatabase.db`; it is opened read-only, with the SQLite that comes with Windows, and only when there is a new notification. That there is one shows in the size and
the time of that file and its write-ahead log: asking Windows for the list takes several calls into another process for every notification in it, which with
50 of them was all the work an idle Smooth did (`core/looks.rs`). If reading ever stops working, the icon of the app
is shown instead.

The same text can say where a click leads. An address that anybody can open is opened; what only the sender understands is not guessed at, and the app
comes forward instead. A message never puts a window away, as a click on the icon does.

Windows has no official way to keep only its banners away. `platform/banners.rs` uses what the switch for “do not disturb” in its settings talks to, which is
not documented. A notification still gets onto the list then, but without a banner or a sound. The level is `PriorityOnly`, because the stricter `AlarmsOnly`
also swallows calls and reminders. If the user wanted quiet before, or changes it in the meantime, that stays.

Windows remembers this switch even over a restart, so there is more of a net than for the taskbar. Nothing is switched before two notes are written:
`banners.txt`, with the number of the process it belongs to, and a line under `RunOnce` in the registry. Either is enough to know that it has to go back, and
both go only once Windows has confirmed that it is off. These put it back: the main process on its way out or when Windows shuts down, the guard after a crash
(also when an older version that knows nothing of it runs by then), the next start, `smooth --restore`, and `smooth --tidy`, which Windows itself runs from
that line at the next sign-in, whether Smooth starts with Windows or not. The uninstaller waits until the running copy has ended, puts it back before it removes
anything, and says so if Windows refuses. Several of them may meet, such as `--tidy` and the next start after a power cut, so a mutex lets only one of all
processes at the switch and the notes at a time: otherwise one could throw away a note that another has just written. What no program can cover: a power cut after which `smooth.exe` is deleted without signing in.

The sound is played only while Windows is quiet because of us,
so none is heard twice; if the switch ever stops working, Windows goes on showing and sounding as before. What Windows lets through
(`toast::sound`) has no sound of ours.

## Uninstalling

Windows has a list of apps and a list of uninstallers, and nothing that ties one to the other. `core/removal.rs` does, by the name without its
version, the program the entry shows as its icon, and the folder. A folder that holds several entries proves nothing, and two entries that fit equally
well are none. Then, and for everything without an entry, the menu leads to *Installed apps* in the settings of Windows.

Packages are removed by Windows directly, games by Steam, and the rest by their own uninstaller. Quite a few of those ask nothing, so Smooth does, and
names what the entry says: “Git”, not the “Git Bash” that was clicked. As uninstallers copy themselves elsewhere and end at once, the end of the
process means nothing. An app counts as gone when its entry is, and only then do its pins go.

## Updating

`shell/update.rs` does it, `core/release.rs` reads what GitHub says. Smooth looks for a new version 40 seconds after it starts and every six hours, and tells about each
version once. It never installs anything by itself.

This is a fork, so it looks for releases of the fork: one of the original would take away what was added. `0.6.0+2` is the second release here that is
built on 0.6.0 of the original. It is higher than `0.6.0+1` and lower than `0.6.1`.

A release counts if it is neither a draft nor a preview, its number is higher, and it has a file `smooth.exe` in this repository with a
SHA-256 sum. The sum is the one GitHub works out for every uploaded file, and nothing is run before it matches. It guards against a broken download, not
against somebody who can publish releases here; that would take a signature.

A running program cannot be overwritten, but it can be renamed. So:

1. The download goes next to the program as `smooth.new.exe`, and has to answer `--version` with `Smooth x.y.z`, the version it was announced as.
   A file for another processor, or one that a virus scanner took away, fails here, while nothing has changed yet.
2. The program is renamed to `smooth.old.exe`, the new one to `smooth.exe`.
3. `smooth.old.exe --handover` waits for the running copy to end, starts the new one and watches it for 20 seconds. If it ends badly or has no
   windows by then, the names are changed back, the old version starts, and says what happened.
4. The new copy deletes `smooth.old.exe` once that is over.

So two things have to stay as they are, because older versions rely on them: the name of the file in a release, and the answer to `--version`.

GitHub answers “not found” for a repository that is not public. In that case Smooth asks `gh`, GitHub's own command line tool, if it is installed;
it signs in by itself, and Smooth never sees a token.

## Files

In `%LOCALAPPDATA%\Smooth` (or the folder in `SMOOTH_HOME`):

| | |
|---|---|
| `config.toml` | settings; a wrong value falls back alone, an unreadable file is kept as `config.broken.toml` |
| `todos.json`, `events.json`, `stash.json`, `screen.json` | your data |
| `stash` | the pictures that were copied |
| `taskbar.txt` | there only while the taskbar is hidden |
| `seen.json` | which notifications you have looked at |
| `batteries.json` | how full the batteries of your devices were in the last seven days |
| `timer.json` | there only during an update: the timer that was running |
| `update.json` | which version ran last, and which one you have been told about |
| `claude.json` | the last plan limits Claude Code reported |
| `crash.txt` | the last panic, if there was one; it is not sent anywhere |

Every file is written next to the old one and then swapped in, so a power cut leaves either the old or the new version.

## Trying things

- `smooth --try` starts beside the taskbar and takes no keys.
- `smooth --render <view> out.png [light] [pl|ru] [scale=1.5] [wall=picture.jpg]` paints one view with made-up data and no window: `bar`, `home`,
  `crowd`, `crowd-spread`, `deck`, `month`, `notes`, `start`, `search`, `clips`, `clips-pictures`, `shot`, `quick`, `wifi`, `sound`, `weather`, `switcher`, `settings-look`, `widget-ai`, `pill-timer`, `update`, `updating`, `gear`, `dash` (with `screen=1920x1138`)…
- `smooth --render layers <folder> <view>…` takes views apart: the content without the glass, icons on their own, and `layers.json` with where it all goes.
  Views can have a value there, such as `pill-volume:0.4` or `search:timer 10`. Pictures and the film are put together from these.
- `SMOOTH_HOME` is the data folder. Two copies with different folders can run at once.
- `SMOOTH_SCREEN=1` uses that monitor only, counted from 0; `1,2` uses both. `SMOOTH_TEST=1` is for automatic checks: the program takes neither the focus nor the clipboard.
- `cargo run -p smooth-platform --example probe -- <part>` prints what the platform layer sees.

## Left out on purpose

- An assistant to chat with: not before 1.0. It needs keys, a renderer for answers, and a good reason to be in a shell.
- Updates that install themselves: a shell should not restart in the middle of something.
- Replacing Win+Tab and virtual desktops: Windows has no public interface for them.
