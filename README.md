# PC Bang

Time limits for games on a Windows PC, run like a PC bang, a Korean internet café. The PC is a seat, and an adult's
phone or tablet is the counter.

- **Games** only open through PC Bang, and only while there is time left. Everything else on the PC is free to use, all
  day long.
- **The counter** is a web page. It sets hours for every day, gives more time, stops games for today, prints codes for
  extra time, takes orders for snacks and shows how the day went.
- **The rules live in a Windows service**, not in the window. Closing the window, ending the app or pulling the network
  cable does not lift them.
- **One counter for many PCs**, at home or anywhere else, and one server for many families, who see nothing of each
  other.

## Set it up

First decide where the counter runs:

| | Good for | Needs |
| --- | --- | --- |
| **On one of the PCs** | trying it out, one home | nothing else. The counter is only there while that PC is on |
| **On a server** | PCs in several homes | a small server: [A server for several homes](#a-server-for-several-homes) |

You can start on a PC and move to a server later. The PCs then join once more, and their history starts anew.

### On every PC

1. Sign in to Windows as an administrator, then download and run
   [PC-Bang-setup.exe](https://github.com/jaewookng/pcbang/releases/latest/download/PC-Bang-setup.exe). It is not
   signed, so there may be two warnings. In the browser, choose *Keep*. Edge has that behind the three dots next to the
   download, and then *Keep anyway*. In the blue window that comes after, choose *More info*, then *Run anyway*.
2. Open PC Bang. It asks once which counter this PC belongs to:
   - *Start one on this PC*: choose a name and a password for yourself. The window then shows the address for your phone
     under *What the counter sees*.
   - *Join a counter*: on the counter, choose *Add a PC*. It shows the address and a code to type in.

   Until then, nothing is blocked. From then on, games open for an hour from Monday to Thursday, between 3 and 9 PM, and
   for longer from Friday to Sunday. Change that on the counter under *Hours*.
3. **Give whoever plays there a standard account.** An administrator can remove any program, and this one too. The
   counter tells you if somebody uses such an account, and how to change that.

On the phone, *Share*, then *Add to Home Screen* gives the counter an icon.

## What is blocked, and what is not

A game is what Steam, Epic, Battle.net, Riot, GOG, Ubisoft, EA or Xbox have installed as one, about 60 well-known games
by name, Minecraft in any launcher, emulators, apps for cloud gaming, and programs that come with the parts of a game
engine. If one is missing, look on the counter under *Games*, *Look what is open*, and choose *This is a game*. In the
same place, every game can be *Always free* or *Never*.

| Somebody… | and then |
| --- | --- |
| opens a game from the desktop or from Steam | it closes within seconds, and PC Bang offers to open it |
| closes the window, or ends PC Bang in the Task Manager | the rules go on, and the window comes back to say why a game has closed |
| turns off the internet | the PC keeps to its last hours for two weeks. After that, games stay closed until it hears from the counter |
| changes the clock | Windows only lets administrators do that, and the counter's clock is the one that counts |
| tries to stop or uninstall it with a standard account | Windows does not let them |
| does so as an administrator | the service can be stopped and removed. The counter shows that the PC has gone silent |
| starts Windows in safe mode, or another system from a USB stick | nothing. PC Bang does not run there. Few games run in safe mode |
| plays in a browser | nothing. Pages are not looked at, and that includes games and cloud gaming in a browser |
| uses another device | nothing. PC Bang only knows the PCs that it is on |

Some games protect themselves against other programs and may refuse to be closed. The counter says so if that happens.

**When the time is up**, an open game has a minute to finish. Then it is asked to close, as with the X of its window, and
20 seconds later it is ended.

**What the counter sees:** which games are open and for how long, when the PC is on, how busy mouse and keyboard are,
blue screens, and messages. Not the screen, not what is typed, no web pages. The names of other programs are only shown
when an adult looks for a missing game, and the PC says so. Whoever sits there finds the same list in the window.

## A server for several homes

The PCs call the server, so nothing has to be opened in any router. They only need the internet. They do not have to
share a network such as Tailscale either, in which the PCs of all families could reach each other unless its rules
forbid that.

**At a host.** This button sets everything up at Render, with an account of your own:

[![Deploy to Render](https://render.com/images/deploy-to-render-button.svg)](https://render.com/deploy?repo=https://github.com/jaewookng/pcbang)

It uses their smallest machine that can have a disk, which [costs money every month](https://render.com/pricing). When it
is ready, open its address. It asks for the set-up code, which is in Render's dashboard under *Environment* as
`PCBANG_SETUP_CODE`. Whoever types it in runs the server. Any other host works too if it can run the `Dockerfile`, passes
on WebSockets and has a disk for `/data`.

**On a machine of your own** that has a name on the internet:

```
git clone https://github.com/jaewookng/pcbang.git && cd pcbang
echo PCBANG_DOMAIN=play.example.com > .env
docker compose up -d
docker compose logs counter     shows the set-up code
```

**On a PC at home**, without a machine elsewhere: start the counter on that PC, install
[Tailscale](https://tailscale.com) there and run `tailscale funnel --bg 8787`. The counter then has an address on the
internet that begins with `https://`, for phones and for PCs in other homes, which need no Tailscale. That PC has to stay
on.

**Other families:** *Settings*, *Invite another family* makes a link. Whoever opens it gets a counter of their own. The
one who runs the server sees who is there and can remove a family, but not what their PCs do. Still, whoever runs a
server holds data about other people's children: only do that for people who know and want it.

**How many PCs:** `server/tests/crowd.py` plays many at once. With 4000 PCs and 400 open counters, the server needed a
third of one core of a laptop and 250 MB of memory, and a PC knew of an adult's tap within 20 ms in 95 of 100 tries.

**Backups:** everything is in one file, `/data/pcbang.db`. Render keeps daily copies of the disk for a week.

## Good to know

- **Time** counts while a game is open and the screen is not locked. A day goes from 5 AM to 5 AM in the family's time
  zone.
- **Codes** are worth extra time at one seat, once and on any day. *Print label* prints from a phone or tablet to any
  printer with AirPrint, and the label fills whatever size is in it. If the printer belongs to a computer, open the
  counter in a browser there.
- **Let a PC go** on the counter under *PC*. Then every game is free there and PC Bang can be removed. If the PC cannot
  reach the counter, the release code from the same page does it. If the counter is lost for good, an administrator runs
  `"C:\Program Files\PC Bang\pcbang-guard.exe" reset` in a terminal that was opened with *Run as administrator*.
- **A forgotten password:** another adult of the family makes a link for a new one under *Settings*. If there is none,
  whoever runs the server types `python -m pcbang password NAME --data /data/pcbang.db` on it. On a PC that runs its own
  counter, that is, in a terminal as administrator:
  ```
  cd "C:\Program Files\PC Bang\server"
  .\python.exe -m pcbang password NAME --data "C:\ProgramData\PC Bang\counter\pcbang.db"
  ```
- **Updates:** the server first, then run the installer again on every PC. The rules and the time that was used stay.
  Versions before 0.5 did not know families: a PC that is updated from one of them is asked once which counter it belongs
  to, and members, sales and codes from before are not taken over.
- **The phone cannot open the address of a counter on a PC:** they have to be in the same network, or both need
  [Tailscale](https://tailscale.com), and then the address that begins with 100 is the right one. Type the whole
  address, with `http://` in front.
- **Encryption:** a PC only talks to a counter on the internet through HTTPS. In the home network and in Tailscale,
  which encrypts by itself, plain HTTP is fine.
- **Windows blocks the installer and offers no *Run anyway*.** Then Smart App Control is on, which only lets signed or
  well-known apps run. It can be turned off in Windows Security under *App & browser control*, but that makes the PC less
  safe, and some versions of Windows cannot turn it on again without a reset.
- **What went wrong** is in `guard\guard.log` and `counter\counter.log` in `C:\ProgramData\PC Bang`, for administrators.
- **Tested** on fresh Windows machines at GitHub with small programs in place of games. Real games, above all those that
  protect themselves against cheats, can behave in other ways.

## More games

`games.json` in `C:\Program Files\PC Bang` says how well-known games are found and started. To change it, an
administrator copies it to `C:\ProgramData\PC Bang` and edits the copy, which updates leave alone. A game from elsewhere
needs a line like this:

```json
{ "id": "mygame", "name": "My Game", "path": "C:\\Games\\My Game\\game.exe", "programs": ["game.exe"] }
```

`programs` are the files that run while the game is open.

## Work on it

| Folder | What |
| --- | --- |
| `server/` | Python and SQLite: families, their PCs, hours and codes |
| `src/counter/` | Svelte: the counter on a phone or tablet |
| `src/pc/` | Svelte: the window on the PC |
| `src-tauri/guard/` | Rust: the guard. It finds games, ends the ones that may not be open, and talks to the server |
| `src-tauri/src/` | Rust: the window's program. It shows what the guard says and opens games |

Needs Node 24, uv and Rust.

```
cd server && uv run python -m pcbang --demo      a made-up family. Nothing is saved
npm install
npm run dev                                      the pages, with that server beside it
npm run build                                    into server/pcbang/web and src-tauri/local
npm run check                                    types
cd server && uv run pytest                       the server's rules
cd server && uv run python tests/crowd.py 1000   how much a server can carry
cd src-tauri && cargo test -p pcbang-guard       the guard's rules
cd src-tauri && cargo build -p pcbang-guard --bins --examples    for the stories
npx playwright-core install webkit               once, so that the adults' pages run in Safari's engine
npm run story                                    whole days through the real pages, server and guard
src-tauri/collect.sh && npm run tauri build      the installer, on Windows
```

`.github/workflows/windows.yml` runs all of this, then installs PC Bang on fresh Windows machines and tries to get around
it: `e2e/windows.mjs` and `e2e/wall.mjs`. Do not run those two on your own PC. They use the mouse and the keyboard, make a
second account, pretend that games are installed and end services. Pushing a tag such as `v0.5.0` also publishes the
installer.
