# PC Bang

Turns Windows PCs into seats of a PC bang, a Korean internet café, and an iPad into its counter.

The seat is an app in an ordinary window: type in a code, start games from a wall of signs, order snacks and
call staff. The counter is a web page that sells time and prints the code for it on a label, takes food orders
and keeps the books. It is also a baby monitor: it shows who plays what, how busy mouse and keyboard are and how
the PC is doing, and it rings when something is up. The seats that no PC has are only for show, with made-up
customers who come and go.

## Set it up

1. **On the PC**, download and run
   [PC-Bang-setup.exe](https://github.com/jaewookng/pcbang/releases/latest/download/PC-Bang-setup.exe).
   It is not signed, so there may be two warnings. In the browser, choose *Keep*. Edge has that behind
   the three dots next to the download, and then *Keep anyway*. In the blue window that comes after,
   choose *More info*, then *Run anyway*.
2. Start PC Bang. The first time can take a minute. At the bottom of the window are the address of the
   counter and a PIN.
3. **On an iPad in the same Wi-Fi**, open that address in Safari and enter the PIN. It asks only once.
   *Share*, then *Add to Home Screen* gives it an icon and the whole screen.

The PC is seat 7. On the iPad, tap *Sell time*, *1 h*, then *Card*, and there is a label with a code. Print it,
type the four digits in at the seat, and the clock starts.

## The monitor

- **What it shows:** which game is open, how busy mouse and keyboard were in the last five minutes, the time
  left, the last food, how the PC is doing, and everything that happened on a day.
- **What it never sees:** what somebody types, what is on the screen and which other programs run. Whoever sits
  at the PC finds the same as the iPad shows under *This PC*.
- **When it rings:** for orders and calls, when the PC loses its connection, after a blue screen, and when a game
  is opened without a code. It can also ring when nobody has touched the PC for a while, or when somebody has
  played for long without a break or without food.
- **Say something** on the iPad, and the PC reads it out.
- **To hear it,** tap the yellow button for sound once, keep silent mode off, and leave the counter in front. In
  the iPad's settings, *Display & Brightness*, *Auto-Lock*, *Never* keeps the screen on.

## Games only through PC Bang

- Games open from the wall, once a code is typed in. One that is opened in any other way closes again within
  seconds, and the window says where it opens. When a session is over, its games close a minute later.
- Everything else is free to use at any time, launchers such as Steam and Battle.net included.
- What counts as a game is what Steam, Battle.net, Riot and Epic have installed as one. Others can be added:
  see *Make it yours*.
- The rule holds for as long as PC Bang runs on the PC. It starts with Windows, next to the clock and without a
  window, unless somebody turns that off under *This PC* or in the Task Manager.
- The switch for the rule is on the iPad, under *Settings* on the monitor.
- Some games keep other programs from closing them. Then the iPad says so.

## More PCs

Every other PC with PC Bang can be a seat at the same counter, with its own codes and games:

1. Install PC Bang there, too, in the same version. If the PCs are on different networks, install
   [Tailscale](https://tailscale.com) on both and sign in with the same account.
2. At its first start, PC Bang asks what the PC is for if it finds another one through Tailscale: choose *A seat
   at …*. Otherwise choose *This PC* at the top of the window, then *Join another PC*, and pick the other one or
   type in the address that the iPad opens.
3. On the iPad, choose a seat for it and tap *Let it in*.

The first PC runs the counter, so PC Bang has to be open there. It does not fall asleep while somebody plays at
another one.

## Good to know

- **Closing the window** leaves PC Bang running next to the clock. A click on its icon there opens it again, and
  *Exit* in the menu of the right button closes it for good. On the PC that runs the counter, the counter closes
  with it and the clocks stand still. Members, time, sales, codes and the PIN are kept. Closing the counter on the
  iPad changes nothing on the PC.
- **Labels.** *Print label* prints from the iPad to any printer with AirPrint, and the label fills whatever
  size is in it. If the printer belongs to a computer, open the counter in a browser there as well. For a
  printer that only works with an app of its own, type the four digits in there. If the button does nothing
  in the counter on the Home Screen, open the counter in Safari.
- **Codes.** A code belongs to the seat it was sold for and works until its time is used up, so whoever
  leaves early can come back with the same label. *Start now* opens the seat without typing it in.
- **While somebody plays**, the window shrinks to a strip with the time left, which stays on top and can
  be dragged. *Use the desktop* does the same.
- **The PIN** is on the sign-in screen of the PC that runs the counter, as long as no counter is open. During a
  session, choose *Step away* to see it.
- **Blue screens.** After one, the iPad shows its stop code, the driver if Windows names one, and what usually
  helps. PC Bang is a program like any other: it brings no driver and leaves the graphics card alone.
- **The iPad cannot open the address.** If the PC shows more than one, try each. If none of them works,
  the two are probably on different networks, which happens when the PC is on a cable.
  [Tailscale](https://tailscale.com) on both links them directly, and the cable stays in. The PC then
  shows an address that begins with 100 as well: use that one. The installer lets the iPad through the
  Windows firewall, but another security program on the PC may have to be told, too.
- **Windows blocks the installer and offers no *Run anyway*.** Then Smart App Control is on, which only
  lets signed or well-known apps run. It can be turned off in Windows Security under *App & browser
  control*, but that makes the PC less safe, and some versions of Windows cannot turn it on again without
  a reset.
- **Updates.** Download and run the installer again, on every PC. Nothing is lost, and the page on the iPad loads
  itself again.
- **Starting over.** Exit PC Bang and delete the folder `%APPDATA%\app.pcbang.shell`. That forgets
  members and sales, and there is a new PIN.
- **It does not start.** The reason is in `server.log` in the same folder.
- **Network.** The app sends nothing to anybody but the iPad and the other PCs, and there is no account. In the
  home network they talk plain HTTP. Tailscale encrypts what goes through it.
- **Tested** on fresh Windows machines at GitHub and in Safari's browser engine, with small programs in
  place of games and of Tailscale. Not yet with real games, on a real iPad or with a label printer.

## Make it yours

The wall shows what is found on the PC: the games of Steam, Battle.net, Riot and Epic wherever they are
installed, and Steam, Discord and Edge themselves. `games.json` in `C:\Program Files\PC Bang` says how each is
found and started, and `venue.toml` in its `server` folder has the prices, the menu, the floor plan and the
names and colours on the wall. To change one of them, copy it to `C:\ProgramData\PC Bang`, edit the copy and
start PC Bang again. Updates leave the copy alone.

A game from elsewhere needs a line in `games.json`:

```json
{ "id": "mygame", "name": "My Game", "path": "C:\\Games\\My Game\\game.exe", "programs": ["game.exe"] }
```

`programs` are the files that run while the game is open. Without them it is a program that is free to use. For
colours of its own, it also gets a place in `venue.toml`:

```toml
[[games]]
id = "mygame"
name = "My Game"
sign = ["#2B2C2F", "#F2EDDF"]   # background and lettering
```

## Work on it

| Folder | What |
| --- | --- |
| `server/` | Python and SQLite: rules, prices, sales, the monitor, the API and the made-up customers |
| `src/` | Svelte: the screens of the counter and the seat |
| `src-tauri/` | Rust: the Windows app. It runs the server, shows the seat, finds, starts and closes games and tells the server how the PC is doing |

Needs Node 24, uv and Rust.

```
cd server && uv run python -m pcbang --seat 7    the same as on the PC, in a browser
cd server && uv run python -m pcbang --demo      every seat works, at /seat?as=1 to 40, and nothing is saved
npm install
npm run dev                                      the screens, with one of these servers beside it
npm run build                                    into server/pcbang/web, which the server serves
npm run check                                    types
npm run story                                    two evenings through the real screens and server
npx playwright-core install webkit               once, so that the story's counter runs in Safari's engine
cd server && uv run pytest                       the rules and the API
cd src-tauri && cargo test                       the app
src-tauri/bundle-server.sh && npm run tauri build    the installer, on Windows
```

`.github/workflows/windows.yml` runs all of this, then installs the app on fresh Windows machines and uses it
(`e2e/windows.mjs` and `e2e/watch.mjs`). Do not run that last part on your own PC: it uses the mouse and the
keyboard, pretends that games are installed and removes the app at the end. Pushing a tag such as `v0.4.0` also
publishes the installer.
