import argparse
import json
import sys
from concurrent.futures import ThreadPoolExecutor
from itertools import groupby
from pathlib import Path
from time import monotonic, sleep
from urllib.error import HTTPError
from urllib.request import Request, urlopen
from uuid import uuid4


def post(url, event):
    request = Request(url, data=json.dumps(event, ensure_ascii=False).encode(),
                      headers={"Content-Type": "application/json"})
    started = monotonic()
    try:
        response = urlopen(request, timeout=8)
    except HTTPError as error:
        response = error
    with response:
        status, body = response.status, json.load(response)
    elapsed = monotonic() - started
    if elapsed >= 8:
        raise ValueError(f"seq {event['seq']} exceeded eight seconds ({elapsed:.2f}s)")
    return status, body, elapsed


def compare(row, status, body):
    seq = row["event"]["seq"]
    if status != row["status"] or not isinstance(body, dict):
        raise ValueError(f"seq {seq}: expected HTTP {row['status']}, got {status}: {body}")
    for key, expected in row["body"].items():
        if key == "explanation":
            if not isinstance(body.get(key), str) or not body[key].strip():
                raise ValueError(f"seq {seq}: missing money-event explanation")
        elif key not in body or json.dumps(body[key], sort_keys=True) != json.dumps(expected, sort_keys=True):
            raise ValueError(f"seq {seq}: expected {key}={expected!r}, got {body.get(key)!r}")


def replay(fixture, base_url):
    night = json.loads(fixture.read_text(encoding="utf-8"))
    session = f"demo-night-0-{uuid4().hex}"
    url = base_url.rstrip("/") + "/decide"
    print(f"Night 0 | {url} | fresh demo session", flush=True)

    def deliver(row):
        event = {**row["event"], "session_id": session}
        status, body, elapsed = post(url, event)
        compare(row, status, body)
        print(f"seq {event['seq']}  {event['type']:<14}  HTTP {status}  {body['decision']}  ({elapsed:.2f}s)", flush=True)
        if event["type"] == "TRANSFER" and body["decision"] == "HOLD":
            print(f"  Rules: {', '.join(body['matched_rules'])} | Reasons: {', '.join(body['reason_codes'])}")
            print(f"  Facts: {json.dumps(body['facts'], ensure_ascii=False, sort_keys=True)}")
            print(f"  Available balance: {body['balance_after']:,} Taka", flush=True)
            retry_status, retry_body, _ = post(url, event)
            if (retry_status, retry_body) != (status, body):
                raise ValueError(f"seq {event['seq']}: the duplicate did not replay the original response")
            print(f"  Extra retry: identical reply; still {retry_body['balance_after']:,} Taka available.", flush=True)

    deliveries = night["deliveries"]
    for (kind, block), rows in groupby(deliveries, lambda r: (r["wave"], r.get("block"))):
        if kind == "seq":
            for row in rows:
                deliver(row)
        elif kind == "ooo":
            by_seq = {row["event"]["seq"]: row for row in rows}
            order = night["waves"][block]["order"]
            print(f"Out-of-order wave: sending {order}", flush=True)
            with ThreadPoolExecutor(max_workers=len(order)) as pool:
                pending = []
                for index, seq in enumerate(order):
                    if index:
                        sleep(0.035)
                    pending.append(pool.submit(deliver, by_seq[seq]))
                for call in pending:
                    call.result()
        else:
            raise ValueError(f"Unrecognized Night 0 wave: {kind}")
    print(f"Night 0: {len(deliveries)}/{len(deliveries)} deliveries matched on graded fields.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Replay the organizer's Night 0 file in a fresh demo session.")
    parser.add_argument("fixture", type=Path, help="Path to the external Night_Watch_Night_0.json")
    parser.add_argument("--base-url", default="https://ruet.ahmedtrooper.me", help="Night Watch API base URL")
    args = parser.parse_args()
    try:
        replay(args.fixture, args.base_url)
    except (OSError, ValueError, KeyError) as error:
        sys.exit(f"Replay failed: {error}")
