# PC Bang

Runs a PC bang from one Python server. The server keeps members, time, orders and sales, and serves
every screen. The counter is a web page, made for an iPad. On the seats, a small Windows app shows
the screens and adds what a web page cannot do: lock the PC, start games and stay on top of them.

| Folder | What | Runs on |
| --- | --- | --- |
| `server/` | Python and SQLite: rules, prices, sales, and the API | One PC that stays on. It can be a seat too |
| `src/` | Svelte: the counter and seat screens | Served by the server |
| `src-tauri/` | Rust: the Windows app | Every seat |
| `windows/` | The built app, not in git | Every seat |

## Try it

```
cd server
uv run python -m pcbang --demo
```

- Counter: http://localhost:8787/counter, password `demo`
- A seat: http://localhost:8787/seat?as=12, member `demo`, password `demo1234`

The customers are made up and nothing is saved. In a browser the seat cannot lock the PC or start
games. Everything else works. Add `--host 0.0.0.0` to open it from an iPad too, at the address it
prints then. On Windows, `start-server.bat --demo --host 0.0.0.0` does the same without uv.

## Open for real

1. **Venue.** Edit `server/venue.toml`: floor plan, prices, menu, games. The prices in it are examples.
2. **Server.** In Windows, set the network to *Private* first: Settings, Network & internet, then the
   properties of the Wi-Fi. Install Python 3.11 or newer, run `start-server.bat`, and allow Python
   when Windows asks. The first start prints the counter password once, so write it down. Every start
   prints the address for the other screens. The router may hand out a new one some day, so reserve
   it for this PC there. To start the server with Windows, put a shortcut to the file into the folder
   that `shell:startup` opens. The server keeps the PC awake, but a laptop also has to stay plugged in
   and open.
3. **Counter.** On an iPad in the same Wi-Fi, open the address printed next to *Counter* in Safari.
   Share, then *Add to Home Screen*, makes it an app without Safari around it. Sign in there. Orders
   and calls ring only while it is in front, so set Settings, Display & Brightness, Auto-Lock to
   *Never* and turn silent mode off. Any other browser works too, and so does the Windows app with
   *Counter* chosen.
4. **Seats.** Put the app on the PC. Either run the installer, which GitHub keeps under *Actions* in the
   newest *Windows app* run (sign in to download it), or copy the whole `windows` folder if you built
   it yourself and run `PC Bang.exe`. It is not signed, so Windows may ask: choose *More info*, then
   *Run anyway*. If there is no such choice, Smart App Control is on, which only lets signed or
   well-known apps run. It is in Windows Security under App & browser control. Turning it off makes
   the PC less safe, and some versions of Windows cannot turn it on again without a reset. The
   installer also adds Microsoft's WebView2 runtime where it is missing, as on a Windows 10 PC
   without Edge. The folder does not.

   Choose Seat, enter the address that the server printed next to *Seats*, and make up a maintenance
   PIN. On the PC that runs the server the address is `localhost`, which never changes. At the
   counter, pick a seat and choose *Pair PC*. Type the code at the seat. One code works for every PC
   for 15 minutes.

   The PC is locked from then on. To get out, choose *Staff* and enter the counter password, or the
   PIN when the server is off.
5. **Games.** `games.json` next to the app says which file each game id starts. To change it, copy it
   to `C:\ProgramData\PC Bang\games.json` and edit the copy, which updates leave alone. A game that is
   not in the list, or whose file is missing, shows as not installed. A new game also needs an entry
   in `venue.toml`. The web browser there is Edge in a private window of its own, so what a customer
   signed in to is gone when the session ends.

## Good to know

- **Not tried on a real PC or iPad yet.** After every change, a Windows machine at GitHub installs the
  app, tries to get out of the lock, and starts and closes the web browser and two small programs in
  place of games. The counter is tested in an iPad's browser engine. Try one PC with your own games first.
- **Backup.** Everything is in `server/pcbang.db`. Stop the server before you copy it.
- **Forgotten counter password.** Run `start-server.bat password` on the server PC, then restart the server.
- **After each customer.** The app closes the games it started. Programs that run as administrator, or
  that were running before, stay open, so turn off starting with Windows in Steam, Discord and the
  like. Accounts that customers leave signed in inside a game stay signed in. Set `after = "restart"`
  in `venue.toml` and use a tool that resets the disk at restart.
- **Leaving the lock.** Windows does not let an app block Ctrl+Alt+Del. Someone who ends the app in
  Task Manager gets to the desktop, and the counter hears within seconds that the seat stopped
  answering. A Windows policy can turn Task Manager off for the seat accounts.
- **Server off.** Seats that are open stay open, and nobody is charged for the time it was off.
- **The iPad cannot open the address.** Check that it is in the same Wi-Fi, not the one for guests, and
  that Windows calls the network *Private* and lets Python through its firewall. If the server printed
  two addresses, try the other one.
- **Touchpads.** On a laptop, a swipe with three or four fingers can show the overview of all windows
  for a second before the lock is back. To rule that out, set these gestures to *Nothing* in Settings,
  Bluetooth & devices, Touchpad.
- **Network.** Screens and server talk plain HTTP. Keep them on a network that customers' phones cannot
  join.

## Work on it

Needs Node 24, uv and Rust.

```
npm install
npm run dev                          the screens, with the demo server running beside it
npm run build                        into server/pcbang/web, which the server serves
npm run check                        types
npm run story                        an evening through the real screens and server
npx playwright-core install webkit   once, so that the story's counter runs in an iPad's browser engine
cd server && uv run pytest           the rules and the API
cd src-tauri && cargo test           the app
npm run tauri build                  the installer, on Windows
./build-windows.sh                   windows/PC Bang.exe, on a Mac or Linux machine
```

`.github/workflows/windows.yml` runs all of this on Windows, keeps the installer, and then uses the
installed app like a customer would (`e2e/windows.mjs`). Do not run that last part on your own PC: it
installs the app and takes over the screen.
