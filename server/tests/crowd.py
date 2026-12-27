"""How many PCs can one server look after? Fills a database with families, starts the real server and plays all of
their PCs at once: python tests/crowd.py 1000. It takes about a minute and says how busy the server was, and how long
it took from an adult's tap until the PC knew."""

import argparse
import asyncio
import json
import random
import resource
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path

from websockets.asyncio.client import connect

from pcbang import db
from pcbang.auth import hash_password
from pcbang.house import House

PORT = 8799
AT_HOME = 2  # PCs in a family
LOOKING = 0.2  # of the families have a counter open


def fill(file: Path, pcs: int) -> list[dict]:
    house, secret, homes = House(db.connect(str(file))), hash_password("kimchi stew"), []
    for i in range(pcs // AT_HOME):
        who = house.new_family(f"adult{i}", secret, f"Home {i}", "Asia/Seoul", "en", owner=not i)
        keys = []
        for name in ("Min", "Joon")[:AT_HOME]:
            number = house.add_seat(who, name)
            keys.append((number, house.join(house.join_code(who, number)["code"], f"PC-{i}")[1]))
        homes.append({"cookie": f"pcbang={house.sign_in(who)}", "keys": keys, "watched": i < pcs // AT_HOME * LOOKING, "plan": {}})
    return homes


async def pc(home: dict, number: int, key: str, seen: dict) -> None:
    """Says what a real one does while somebody plays, and notes when a plan arrives."""
    async with connect(f"ws://127.0.0.1:{PORT}/ws/pc", compression=None, open_timeout=60) as ws:
        await ws.recv()
        await ws.send(json.dumps({"type": "hello", "key": key, "version": "0.5.0", "pc": "PC"}))
        while json.loads(await ws.recv())["type"] != "plan":
            pass
        seen["connected"] += 1

        async def talk():
            n = used = 0
            await asyncio.sleep(random.random() * 15)
            while True:
                now, wait = int(time.time()), 2 if home["watched"] else 15
                used += wait
                games = [{"id": "overwatch", "name": "Overwatch", "since": now - used, "counts": True}]
                day = time.strftime("%Y-%m-%d", time.gmtime(now + 9 * 3600 - 5 * 3600))
                await ws.send(json.dumps({"type": "state", "idle": 1, "level": 5, "games": games, "used": {day: used}, "cpu": 40, "memory": 50, "window": True}))
                if random.random() < wait / 300:  # a piece of the story every five minutes
                    n += 1
                    await ws.send(json.dumps({"type": "events", "events": [{"n": n, "at": now, "kind": "game", "id": "overwatch", "name": "Overwatch", "since": now - 300}]}))
                seen["said"] += 1
                await asyncio.sleep(wait)

        talking = asyncio.create_task(talk())
        try:
            async for text in ws:
                words = json.loads(text)
                if words["type"] == "plan" and (waiting := home["plan"].pop(number, None)):
                    seen["took"].append(time.perf_counter() - waiting)
        finally:
            talking.cancel()


async def counter(home: dict, seen: dict) -> None:
    async with connect(f"ws://127.0.0.1:{PORT}/ws/counter", compression=None, additional_headers={"Cookie": home["cookie"]}, open_timeout=60) as ws:
        async for _ in ws:
            seen["shown"] += 1


def give(home: dict, number: int) -> None:
    home["plan"][number] = time.perf_counter()
    ask = urllib.request.Request(f"http://127.0.0.1:{PORT}/api/seats/{number}/time", b'{"minutes":15}', {"content-type": "application/json", "cookie": home["cookie"]})
    urllib.request.urlopen(ask, timeout=30).read()


def busy(server: int) -> tuple[float, float]:
    """Seconds of processor time so far, and megabytes of memory."""
    time_, kilobytes = subprocess.check_output(["ps", "-o", "time=,rss=", "-p", str(server)], text=True).split()
    seconds = 0.0
    for part in time_.replace("-", ":").split(":"):
        seconds = seconds * 60 + float(part)
    return seconds, int(kilobytes) / 1024


async def main(pcs: int, seconds: int) -> None:
    resource.setrlimit(resource.RLIMIT_NOFILE, (min(65536, resource.getrlimit(resource.RLIMIT_NOFILE)[1]),) * 2)
    with tempfile.TemporaryDirectory() as folder:
        file = Path(folder) / "crowd.db"
        homes = fill(file, pcs)
        server = subprocess.Popen([sys.executable, "-m", "pcbang", "--host", "127.0.0.1", "--port", str(PORT), "--data", str(file)], cwd=Path(__file__).parents[1], stdout=subprocess.DEVNULL)
        try:
            for _ in range(100):
                try:
                    urllib.request.urlopen(f"http://127.0.0.1:{PORT}/api/ping", timeout=1).read()
                    break
                except OSError:
                    await asyncio.sleep(0.1)
            alone, seen, began = busy(server.pid), {"connected": 0, "said": 0, "shown": 0, "took": []}, time.perf_counter()
            tasks = [asyncio.create_task(pc(home, *seat, seen)) for home in homes for seat in home["keys"]]
            while seen["connected"] < len(tasks):
                await asyncio.sleep(0.05)
            arrived = time.perf_counter() - began
            tasks += [asyncio.create_task(counter(home, seen)) for home in homes if home["watched"]]
            await asyncio.sleep(3)
            before, began, said = busy(server.pid), time.perf_counter(), seen["said"]
            while time.perf_counter() - began < seconds:
                home = random.choice(homes)
                await asyncio.to_thread(give, home, random.choice(home["keys"])[0])
                await asyncio.sleep(0.1)
            took, after = time.perf_counter() - began, busy(server.pid)
            waits = sorted(seen["took"])
            at = lambda share: f"{waits[int((len(waits) - 1) * share)] * 1000:.0f} ms"
            print(f"{len(tasks) - sum(h['watched'] for h in homes)} PCs of {len(homes)} families, {sum(h['watched'] for h in homes)} counters open")
            print(f"  all of them connected at once, and had their plans after {arrived:.1f} s")
            print(f"  processor: {(after[0] - before[0]) / took:.0%} of one core for {(seen['said'] - said) / took:.0f} reports a second. Memory: {after[1]:.0f} MB, {alone[1]:.0f} MB without anybody")
            print(f"  from an adult's tap until the PC knew: half within {at(0.5)}, 95 of 100 within {at(0.95)}, the slowest {at(1)} ({len(waits)} tries)")
            broken = [t for t in tasks if t.done()]
            print(f"  connections lost: {len(broken)}" + "".join(f"\n    {t.exception()}" for t in broken[:3]))
            for task in tasks:
                task.cancel()
            await asyncio.gather(*tasks, return_exceptions=True)
        finally:
            server.terminate()
            server.wait()


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("pcs", type=int, nargs="?", default=1000)
    p.add_argument("--seconds", type=int, default=30)
    a = p.parse_args()
    asyncio.run(main(a.pcs, a.seconds))
