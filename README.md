# PC Bang

Turns a Windows PC into a seat of a PC bang, a Korean internet café. The seat is an app in an ordinary
window: buy time, start games from a wall of signs, order snacks and call staff. The counter is a web
page, made for an iPad: it sells time and prints the code for it on a label, takes food orders, answers
calls and keeps the books. The other 39 seats on the floor plan are only for show, with made-up customers
who come and go.

## Set it up

1. **On the PC**, download and run
   [PC-Bang-setup.exe](https://github.com/jaewookng/pcbang/releases/latest/download/PC-Bang-setup.exe).
   It is not signed, so there may be two warnings. In the browser, choose *Keep*. Edge has that behind
   the three dots next to the download, and then *Keep anyway*. In the blue window that comes after,
   choose *More info*, then *Run anyway*.
2. Start PC Bang. The first time can take a minute. At the bottom of the screen are the address of the
   counter and a PIN.
3. **On an iPad in the same Wi-Fi**, open that address in Safari and enter the PIN. It asks only once.
   *Share*, then *Add to Home Screen* gives it an icon and the whole screen.

The PC is seat 7, and the counter opens with it. Tap *1 h*, then *Card*, and there is a label with a code.
Print it, type the four digits in at the seat, and the clock starts.

## Good to know

- **It is only a window.** Close it, minimize it or switch to something else at any time. PC Bang never
  closes a game, never turns the PC off and does not start with Windows.
- **Labels.** *Print label* prints from the iPad to any printer with AirPrint, and the label fills whatever
  size is in it. If the printer belongs to a computer, open the counter in a browser there as well. For a
  printer that only works with an app of its own, type the four digits in there. If the button does nothing
  in the counter on the Home Screen, open the counter in Safari.
- **Codes.** A code belongs to the seat it was sold for and works until its time is used up, so whoever
  leaves early can come back with the same label. *Start now* opens the seat without typing it in.
- **The counter runs inside the app.** While the app is closed, the iPad has no connection and the clock
  stands still. Members, time, sales, codes and the PIN are kept.
- **While somebody plays**, the window shrinks to a strip with the time left, which stays on top and can
  be dragged. *Use the desktop* does the same. When the time is up, the PC says so, and three minutes
  later the seat is free again unless the counter sells more time. Games stay open.
- **The PIN** is on the PC's sign-in screen as long as no counter is open. During a session, choose
  *Step away* to see it.
- **Orders and calls** ring on the iPad only while the counter is in front, so tap the yellow button
  for sound once, keep silent mode off, and set Auto-Lock to *Never* for the evening.
- **The iPad cannot open the address.** If the PC shows more than one, try each. If none of them works,
  the two are probably on different networks, which happens when the PC is on a cable.
  [Tailscale](https://tailscale.com) on both links them directly, and the cable stays in. The PC then
  shows an address that begins with 100 as well: use that one. The installer lets the iPad through the
  Windows firewall, but another security program on the PC may have to be told, too.
- **Windows blocks the installer and offers no *Run anyway*.** Then Smart App Control is on, which only
  lets signed or well-known apps run. It can be turned off in Windows Security under *App & browser
  control*, but that makes the PC less safe, and some versions of Windows cannot turn it on again without
  a reset.
- **Starting over.** Close PC Bang and delete the folder `%APPDATA%\app.pcbang.shell`. That forgets
  members and sales, and there is a new PIN.
- **It does not start.** The reason is in `server.log` in the same folder.
- **Network.** The app sends nothing out of the home network. Within it, the iPad and the PC talk plain HTTP.
- **Tested** on fresh Windows machines at GitHub and in Safari's browser engine, with small programs in
  place of games. Not yet with real games, on a real iPad or with a label printer.

## Make it yours

The wall shows the games and apps that are found on the PC: those of Steam, Battle.net and Riot wherever
they are installed, Discord and Edge. `games.json` in `C:\Program Files\PC Bang` says how each of them is
found and started, and `venue.toml` in its `server` folder has the prices, the menu, the floor plan and
the names and colours on the wall. To change one of them, copy it to `C:\ProgramData\PC Bang`, edit the
copy and start PC Bang again. Updates leave the copy alone.

Another game needs an entry with the same `id` in both files. In `games.json` it is one of these:

```json
{ "id": "mygame", "steam": 570 }
{ "id": "mygame", "path": "C:\\Games\\My Game\\game.exe" }
```

The number is the one in the address of the game's page in the Steam store. In `venue.toml`:

```toml
[[games]]
id = "mygame"
name = "My Game"
sign = ["#2B2C2F", "#F2EDDF"]   # background and lettering
```

## Work on it

| Folder | What |
| --- | --- |
| `server/` | Python and SQLite: rules, prices, sales, the API and the made-up customers |
| `src/` | Svelte: the screens of the counter and the seat |
| `src-tauri/` | Rust: the Windows app. It runs the server, shows the seat, finds and starts games |

Needs Node 24, uv and Rust.

```
cd server && uv run python -m pcbang --seat 7    the same as on the PC, in a browser
cd server && uv run python -m pcbang --demo      every seat works, at /seat?as=1 to 40, and nothing is saved
npm install
npm run dev                                      the screens, with one of these servers beside it
npm run build                                    into server/pcbang/web, which the server serves
npm run check                                    types
npm run story                                    an evening through the real screens and server
npx playwright-core install webkit               once, so that the story's counter runs in Safari's engine
cd server && uv run pytest                       the rules and the API
cd src-tauri && cargo test                       the app
src-tauri/bundle-server.sh && npm run tauri build    the installer, on Windows
```

`.github/workflows/windows.yml` runs all of this, then installs the app on a fresh Windows machine and
uses it (`e2e/windows.mjs`). Do not run that last part on your own PC: it uses the mouse and the keyboard,
pretends that games are installed and removes the app at the end. Pushing a tag such as `v0.3.0` also
publishes the installer.

The server can also run a floor of real seats, which is what the demo and the story use. The Windows app
for that is in the history, before version 0.2.0.
