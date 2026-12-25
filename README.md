# PC Bang

Turns one Windows PC into a seat of a PC bang, a Korean internet café. The PC stays locked until the
counter sells time on it. The counter is a web page, made for an iPad: it sells time, takes food
orders, answers calls and keeps the books. The other 39 seats on the floor plan are only for show, with
made-up customers who come and go.

## Set it up

1. **On the PC**, download and run
   [PC-Bang-setup.exe](https://github.com/jaewookng/pcbang/releases/latest/download/PC-Bang-setup.exe).
   It is not signed, so there may be two warnings. In the browser, choose *Keep*. Edge has that behind
   the three dots next to the download, and then *Keep anyway*. In the blue window that comes after,
   choose *More info*, then *Run anyway*.
2. Make up a counter password and choose *Save and lock this PC*. The first start can take a minute.
3. **On an iPad in the same Wi-Fi**, open the address at the bottom of the lock screen in Safari and
   enter the password. *Share*, then *Add to Home Screen* gives it an icon and the whole screen.

The PC is seat 12, and the counter opens with it. Tap *1 h*, then *Card*, and the PC unlocks.

## Good to know

- **Leaving the lock.** Choose *Staff* at the top right, enter the counter password, then *Exit to
  Windows*. Without the password, press Ctrl+Alt+Del and end *PC Bang* in Task Manager. The counter
  runs on the same PC, so it is gone until somebody starts PC Bang again. Members, time and sales are kept.
- **While time runs** everything on the PC works as usual. *Use the desktop* shrinks the screen to a
  strip with the time left, which can be dragged. When the time is up, the PC locks. Games that were
  started from the wall of games close three minutes later unless the counter sells more time, so save
  first. Everything else stays open.
- **Orders and calls** ring on the iPad only while the counter is in front, so tap the yellow button
  for sound once, keep silent mode off, and set Auto-Lock to *Never* for the evening.
- **The iPad cannot open the address.** Check that it is in the same Wi-Fi as the PC, not the one for
  guests. If the lock screen shows two addresses, try the other one. The installer lets the iPad through
  the Windows firewall, but another security program on the PC may have to be told as well.
- **Windows blocks the installer and offers no *Run anyway*.** Then Smart App Control is on, which only
  lets signed or well-known apps run. It can be turned off in Windows Security under *App & browser
  control*, but that makes the PC less safe, and some versions of Windows cannot turn it on again without
  a reset.
- **Forgotten password.** End the app as above and delete the folder `%APPDATA%\app.pcbang.shell`. That
  also forgets members and sales.
- **It does not start.** The reason is in `server.log` in the same folder.
- **Network.** The app sends nothing out of the home network. Within it, the iPad and the PC talk plain HTTP.
- **Tested** on fresh Windows machines at GitHub and in Safari's browser engine, with small programs in
  place of games. Not yet with real games or on a real iPad.

## Make it yours

Games light up if they are installed in their usual place. `games.json` in `C:\Program Files\PC Bang`
says which file each one starts, and `venue.toml` in its `server` folder has the prices, the menu, the
floor plan and the names and colours on the wall of games. To change one of them, copy it to
`C:\ProgramData\PC Bang`, edit the copy and start PC Bang again. Updates leave the copy alone.

The web browser on the wall is Edge in a private window, so whatever somebody signed in to there is
gone when the session ends.

## Work on it

| Folder | What |
| --- | --- |
| `server/` | Python and SQLite: rules, prices, sales, the API and the made-up customers |
| `src/` | Svelte: the screens of the counter and the seat |
| `src-tauri/` | Rust: the Windows app. It starts the server, locks the PC and starts games |

Needs Node 24, uv and Rust.

```
cd server && uv run python -m pcbang --seat 12   the same as on the PC, in a browser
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
uses it (`e2e/windows.mjs`). Do not run that last part on your own PC: it takes over the screen and
removes the app at the end. Pushing a tag such as `v0.2.0` also publishes the installer.

The server can also run a floor of real seats, which is what the demo and the story use. The Windows app
for that is in the history, before version 0.2.0.
