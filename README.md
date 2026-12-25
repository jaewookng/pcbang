# PC Bang

Runs a PC bang from one Python server on the counter PC. The server keeps members, time, orders and
sales, and serves every screen. A small Windows app shows those screens and adds what a web page
cannot do: lock the PC, start games and stay on top of them.

| Folder | What | Runs on |
| --- | --- | --- |
| `server/` | Python and SQLite: rules, prices, sales, and the API | The counter PC |
| `src/` | Svelte: the seat and counter screens | Served by the server |
| `src-tauri/` | Rust: the Windows app | Every PC |
| `windows/` | The built app, not in git | Every PC |

## Try it

```
cd server
uv run python -m pcbang --demo
```

- Counter: http://localhost:8787/counter, password `demo`
- A seat: http://localhost:8787/seat?as=12, member `demo`, password `demo1234`

The customers are made up and nothing is saved. In a browser the seat cannot lock the PC or start
games. Everything else works.

## Open for real

1. **Venue.** Edit `server/venue.toml`: floor plan, prices, menu, games. The prices in it are examples.
2. **Server.** Install Python 3.11 or newer on the counter PC and run `start-server.bat`. The first
   start prints the counter password once, so write it down. Allow Python on private networks when
   Windows asks, and set the PC to never sleep. To start it with Windows, put a shortcut to the file
   into the folder that `shell:startup` opens.
3. **Counter screen.** Open the printed address in a browser, or run the app and choose Counter.
4. **Seats.** Put the app on the PC. Either run the installer, which GitHub keeps under *Actions* in the
   newest *Windows app* run (sign in to download it), or copy the whole `windows` folder if you built
   it yourself and run `PC Bang.exe`. It is not signed, so Windows may ask: choose *More info*, then
   *Run anyway*. The installer also adds Microsoft's WebView2 runtime where it is missing, as on a
   Windows 10 PC without Edge. The folder does not.

   Choose Seat, enter the address that the server printed next to *Seats*, and make up a maintenance
   PIN. At the counter, click a seat and choose *Pair PC*. Type the code at the seat. One code works
   for every PC for 15 minutes.
5. **Games.** `games.json` next to the app says which file each game id starts. To change it, copy it
   to `C:\ProgramData\PC Bang\games.json` and edit the copy, which updates leave alone. A game that is
   not in the list, or whose file is missing, shows as not installed. A new game also needs an entry
   in `venue.toml`.

## Good to know

- **Not tried on a real PC yet.** The tests pass on a Windows machine at GitHub, but nobody has checked
  the lock, the blocked keys, or starting and closing games. Try one PC first.
- **Backup.** Everything is in `server/pcbang.db`. Stop the server before you copy it.
- **Forgotten counter password.** Run `start-server.bat password` on the counter PC, then restart the server.
- **After each customer.** The app closes the games it started. Programs that run as administrator, or
  that were running before, stay open, and so do any accounts the customer left signed in. Set
  `after = "restart"` in `venue.toml` and use a tool that resets the disk at restart.
- **Leaving the lock.** Windows does not let an app block Ctrl+Alt+Del. Someone who ends the app in
  Task Manager gets to the desktop, and the counter hears within seconds that the seat stopped
  answering. A Windows policy can turn Task Manager off for the seat accounts.
- **Server off.** Seats that are open stay open, and nobody is charged for the time it was off.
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
cd server && uv run pytest           the rules and the API
cd src-tauri && cargo test           the app
npm run tauri build                  the installer, on Windows
./build-windows.sh                   windows/PC Bang.exe, on a Mac or Linux machine
```

`.github/workflows/windows.yml` runs all of this on Windows and keeps the installer.
