#!/usr/bin/env python3
"""Record Rusty's deployments for the Brill dailies in the dashboard's
deployments file, from the hosts that played them.

    probes/tools/brill_deployments.py [--source both|brill|droplet]
                                      [--seat-repo ../rusty-seat-service]
                                      [--from-json FILE] [--host bridge-droplet]
                                      [--deployments probes/brill-deployments.toml]
                                      [--dry-run]

**Brill's hosts (`host = "brill"`, from 2026-12-08).** Thorvald runs the
Brill seat on his own machines from the combined image. Every morning at
06:15 Danish time (Europe/Copenhagen) they pull
`ghcr.io/bridge-craftwork/rusty-seat-service:latest-combined` and switch
only after a real /lead answers. `:latest-combined` moves on every
release tag vX.Y.Z of rusty-seat-service (its CI's
build-and-push-combined job), so a release is in force from the first
06:15 Copenhagen after that job finished: that day's dailies (tables open
at 12:00 Danish) are the first played on it. For each tag that carries
`Dockerfile.combined` and is not in the file yet, this adds a "bidding"
entry (and a "play" entry when the CardBot image changed) with
`confidence = "scheduled"` (the switch itself is not recorded),
`published_at` (the image's publish time, UTC), `effective_at` (that
06:15, UTC), and the versions read from the tag: `seat`, `rbb` (the
rusty-bidding-bot tag its Cargo.toml pins), `card` (the image's default,
Brill; Thorvald's host sets no other as far as we know) and `ben` (the
CardBot image's version). The tags and files come from the local
checkout (`--seat-repo`, tags fetched first) or, without one, from
GitHub (`gh api`); the publish time from the tag's CI run (`gh run`),
falling back to the tag's commit time when gh can't say.

**The droplet (`host = "droplet"`).** rusty-seat-service on the droplet
adds a row to its `deployments` table whenever a start-up's versions
differ from the last row's (its commit, image tag, rusty-bidding-bot,
convention-card, rule pack, card, BEN), and serves them at
`/deployments?key=<dashboard secret>`. It played the dailies until
2026-12-07 and is now the backup (and bridge-classroom's tables); its rows
stay as the backup's record. This asks for them over ssh
(`ssh bridge-droplet curl -s localhost:8006/deployments?key=...`, the key
read from the droplet's .env on the droplet, so it never leaves it), or
reads them from FILE (`{"deployments": [...]}`, the same JSON), and appends
an entry for each change not there yet:

- kind "bidding" when the service's commit, rusty-bidding-bot, the
  convention-card crate, the rule pack or the card changed; kind "play"
  when BEN did; both (two entries, same day) when both did;
- `date`: the first Brill daily played on it. A daily's date is Danish and
  its tables open at 12:00 Danish time, so a start before noon in
  Copenhagen counts from that day, a later one from the next;
- `confidence = "recorded"`, `host = "droplet"`, `started_at` (UTC),
  `recorded_id` (the row's id: a rerun adds nothing), and
  `rbb`/`seat`/`card` or `ben`, the versions it put in force.

**Pack-only releases.** Since rusty-seat-service reads the rule pack at run
time (its `RBB_PACK`, `pack.ref`), a release can move the rules and not the
engine. The service's rows carry `pack_rules_number` and `pack_origin`
(`runtime` or `compiled-in`); each bidding entry then says `rules N` in its
label and records `pack_rules` / `pack_origin`, and one where the pack
changed while rusty-bidding-bot, the convention-card crate and the card did
not is labelled "(pack-only)" with `pack_only = true`. For Brill's hosts the
rules number comes from the tag's `pack.ref`. A row without the fields (an
older image: absent, 0 or empty) reads as unknown and is never a change.

The first recorded row is compared with the versions the hand-kept
entries put in force (their last `rbb`, `card` and `ben`), so the first
deploy of the recording service adds an entry only if it changes those;
every later row is compared with the row before it. brill_dd_data.py
counts the droplet's entries only before the first Brill-host entry, and
lists the later ones as the backup's. Only appends, keeping the file's
comments. If the droplet can't be reached this says so and goes on with
the rest. Then run brill_dd_data.py. Standard library only (plus the git
and gh commands).
"""

import argparse
import datetime
import json
import re
import os
import subprocess
import sys
import tomllib
from zoneinfo import ZoneInfo

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
DENMARK = ZoneInfo("Europe/Copenhagen")
# The remote side: the dashboard key from the droplet's .env, used there.
REMOTE = ("key=$(sed -n 's/^RUSTY_SEAT_SERVICE_DASHBOARD_SECRET=//p' /opt/bridge-craftwork/.env); "
          "curl -s -w '\\n%{http_code}' \"http://localhost:8006/deployments?key=${key}\"")

# What makes a row a bidding change, and a play change.
BIDDING = ("git_sha", "rbb_commit", "convention_card_commit", "pack_id", "card")
PLAY = ("ben_image", "ben_version")


def fetch(host):
    """The droplet's rows, or None (with the reason on stderr) when it has
    no history to give."""
    try:
        out = subprocess.run(["ssh", "-o", "ConnectTimeout=15", host, REMOTE],
                             capture_output=True, text=True, timeout=60)
    except (OSError, subprocess.TimeoutExpired) as e:
        print(f"brill_deployments: ssh {host}: {e}", file=sys.stderr)
        return None
    if out.returncode != 0:
        print(f"brill_deployments: ssh {host} failed: {out.stderr.strip()}", file=sys.stderr)
        return None
    body, _, code = out.stdout.rstrip("\n").rpartition("\n")
    if code != "200":
        why = "the deployed rusty-seat-service predates /deployments" if code == "404" else f"HTTP {code}"
        print(f"brill_deployments: no deployment history on {host} ({why}); nothing changed", file=sys.stderr)
        return None
    try:
        return json.loads(body)["deployments"]
    except (ValueError, KeyError) as e:
        print(f"brill_deployments: unreadable answer from {host}: {e}", file=sys.stderr)
        return None


def first_daily(started_at):
    """The first Brill daily (Danish date) a deployment at `started_at`
    (UTC, RFC 3339) played all of."""
    t = datetime.datetime.fromisoformat(started_at.replace("Z", "+00:00")).astimezone(DENMARK)
    day = t.date() if t.hour < 12 else t.date() + datetime.timedelta(days=1)
    return day.isoformat()


def seat_name(row):
    d = row.get("git_describe") or "unknown"
    if d == "unknown":
        return (row.get("git_sha") or "unknown")[:7]
    return d


def in_force(entries):
    """The rbb, card, BEN and pack versions the file's entries leave in force."""
    now = {}
    for e in sorted(entries, key=lambda e: (e["date"], e.get("started_at", ""), e["kind"])):
        now.update({k: e[k] for k in ("rbb", "seat", "card", "ben", "pack_rules") if e.get(k)})
    return now


def pack_of(row):
    """(rules number or None, origin or None) of a /deployments row. Rows from
    before the service reported them (or from an image that predates the
    fields) have none, or 0 / "": read as unknown, never as a change."""
    n = row.get("pack_rules_number")
    origin = row.get("pack_origin")
    return (n if isinstance(n, int) and n > 0 else None), (origin or None)


def pack_text(row):
    n, origin = pack_of(row)
    return f"rules {n if n else '?'} ({origin or 'origin unknown'})"


def is_pack_only(prev, row):
    """A release that moved the rules and not the engine: the rule pack id
    changed while rusty-bidding-bot, the convention-card crate and the card
    did not. (The seat's own commit and image tag change with every release,
    so they do not count.) Needs a previous row."""
    return bool(prev) and prev.get("pack_id") != row.get("pack_id") and all(
        prev.get(k) == row.get(k) for k in ("rbb_commit", "convention_card_commit", "card"))


def changes(rows, existing):
    """The entries to add for `rows` (oldest first), given the file's
    entries."""
    done = {e.get("recorded_id") for e in existing if e.get("recorded_id") is not None}
    # The first row continues the hand-kept history; later rows, the row
    # before them (the recorded history is complete from its first row).
    # Only the hand-kept entries dated before the first row: a later one
    # (written by hand for a change the rows also record) is not yet in force.
    hand = [e for e in existing if e.get("confidence") != "recorded" and e.get("host") != "brill"]
    first = first_daily(rows[0]["started_at"]) if rows else ""
    before = in_force([e for e in hand if e["date"] < first])
    # A change already written by hand (same kind, day and version) is not
    # added again.
    stated = {(e["date"], e["kind"], e.get("ben") if e["kind"] == "play" else e.get("rbb")) for e in hand}
    out, prev, prev_row = [], None, None
    for row in rows:
        if prev is None:
            # Against the hand-kept history: only what it records.
            bidding = (before.get("rbb") != row["rbb_tag"]
                       or (before.get("card") and before["card"] != row["card"]))
            play = before.get("ben") != row["ben_version"]
            changed = [k for k, a in (("rbb_tag", before.get("rbb")), ("card", before.get("card")),
                                      ("ben_version", before.get("ben"))) if a != row[k]]
            old = {"rbb_tag": before.get("rbb"), "card": before.get("card"), "ben_version": before.get("ben")}
        else:
            changed = [k for k in BIDDING + PLAY + ("rbb_tag", "convention_card_tag", "git_describe",
                                                    "pack_rules_number", "pack_origin")
                       if prev.get(k) != row.get(k)
                       # A row from before the pack fields reads as unknown, not as a change.
                       and not (k in ("pack_rules_number", "pack_origin") and not prev.get(k))]
            bidding = any(k in changed for k in BIDDING)
            play = any(k in changed for k in PLAY)
            old = prev
        prev_row, prev = prev, row
        if row["id"] in done or not (bidding or play):
            continue
        common = {
            "date": first_daily(row["started_at"]),
            "confidence": "recorded",
            "host": "droplet",
            "started_at": row["started_at"],
            "recorded_id": row["id"],
        }
        pack_only = is_pack_only(prev_row, row)
        diff = "; ".join(f"{k} {old.get(k) or '?'} -> {row.get(k)}" for k in changed
                         if k not in ("git_sha", "rbb_commit", "convention_card_commit") + PLAY)
        evidence = (f"rusty-seat-service deployments row {row['id']}, started {row['started_at']}: "
                    f"seat {seat_name(row)} (image :{row.get('image_tag')}), rbb {row['rbb_tag']} "
                    f"({row['rbb_commit'][:7]}), convention-card {row['convention_card_tag']}, "
                    f"pack {row['pack_id']} ({pack_text(row)}), card {row['card']}, BEN {row['ben_version']}")
        if bidding and (common["date"], "bidding", row["rbb_tag"]) in stated:
            bidding = False
        if play and (common["date"], "play", row["ben_version"]) in stated:
            play = False
        if bidding:
            rules, origin = pack_of(row)
            label = f"seat {seat_name(row)} / rbb {row['rbb_tag']}"
            if rules:
                label += f" / rules {rules}"
            if pack_only:
                label += " (pack-only)"
            entry = {**common, "kind": "bidding", "label": label,
                     "what": f"Recorded: {'pack-only release: ' if pack_only else ''}"
                             f"{diff or 'a new seat-service build'}",
                     "evidence": evidence,
                     "rbb": row["rbb_tag"], "seat": seat_name(row), "card": row["card"]}
            if pack_only:
                entry["pack_only"] = True
            if rules:
                entry["pack_rules"] = rules
            if origin:
                entry["pack_origin"] = origin
            out.append(entry)
        if play:
            out.append({**common, "kind": "play", "label": f"BEN {row['ben_version']}",
                        "what": f"Recorded: BEN {old.get('ben_version') or '?'} -> {row['ben_version']}",
                        "evidence": evidence, "ben": row["ben_version"]})
    return out


# ---- Brill's hosts: release tags of rusty-seat-service ----

SEAT_GH = "bridge-craftwork/rusty-seat-service"
PULL_AT = datetime.time(6, 15)  # Copenhagen: Thorvald's hosts pull :latest-combined


def effective(published):
    """The first 06:15 Europe/Copenhagen at or after `published` (aware)."""
    t = published.astimezone(DENMARK)
    at = datetime.datetime.combine(t.date(), PULL_AT, tzinfo=DENMARK)
    if at < t:
        at = datetime.datetime.combine(t.date() + datetime.timedelta(days=1), PULL_AT, tzinfo=DENMARK)
    return at


def utc(t):
    return t.astimezone(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def parse_time(text):
    return datetime.datetime.fromisoformat(text.strip().replace("Z", "+00:00"))


def run(cmd, cwd=None):
    """stdout of a command, or None if it fails."""
    try:
        out = subprocess.run(cmd, cwd=cwd, capture_output=True, text=True, timeout=60)
    except (OSError, subprocess.TimeoutExpired):
        return None
    return out.stdout if out.returncode == 0 else None


def default_seat_repo():
    """../rusty-seat-service beside this checkout, or beside the main
    checkout when this is a worktree."""
    here = os.path.join(os.path.dirname(ROOT), "rusty-seat-service")
    if os.path.isdir(here):
        return here
    common = run(["git", "-C", ROOT, "rev-parse", "--path-format=absolute", "--git-common-dir"])
    if common:
        main = os.path.dirname(common.strip())
        there = os.path.join(os.path.dirname(main), "rusty-seat-service")
        if os.path.isdir(there):
            return there
    return None


class SeatSource:
    """The seat repository's tags and files: a local checkout, else GitHub."""

    def __init__(self, repo):
        self.repo = repo if repo and os.path.exists(os.path.join(repo, ".git")) else None
        if self.repo:
            run(["git", "-C", self.repo, "fetch", "-q", "--tags", "origin"])  # best effort

    def where(self):
        return "local checkout" if self.repo else f"GitHub {SEAT_GH}"

    def tags(self):
        """[(tag, commit time)] for the vX.Y.Z tags, oldest first."""
        out = []
        if self.repo:
            text = run(["git", "-C", self.repo, "tag", "-l", "v*", "--format",
                        "%(refname:short)\t%(*committerdate:iso-strict)%(committerdate:iso-strict)"])
            for line in (text or "").splitlines():
                name, _, when = line.partition("\t")
                if when:
                    out.append((name, parse_time(when[:25])))
        else:
            text = run(["gh", "api", "--paginate", f"repos/{SEAT_GH}/tags", "--jq", ".[].name"])
            for name in (text or "").split():
                when = run(["gh", "api", f"repos/{SEAT_GH}/commits/{name}", "--jq", ".commit.committer.date"])
                if when:
                    out.append((name, parse_time(when)))
        out = [t for t in out if re.fullmatch(r"v\d+\.\d+\.\d+", t[0])]
        return sorted(out, key=lambda t: tuple(int(x) for x in t[0][1:].split(".")))

    def show(self, tag, path):
        if self.repo:
            return run(["git", "-C", self.repo, "show", f"{tag}:{path}"])
        return run(["gh", "api", f"repos/{SEAT_GH}/contents/{path}?ref={tag}",
                    "-H", "Accept: application/vnd.github.raw"])


def published(tag, tries=3):
    """When the tag's CI finished pushing :latest-combined (UTC), from gh, or
    None. gh fails now and then, so it is asked again."""
    for _ in range(tries):
        got = published_once(tag)
        if got:
            return got
    return None


def published_once(tag):
    rid = run(["gh", "run", "list", "--repo", SEAT_GH, "--workflow", "ci.yml", "--branch", tag,
               "--event", "push", "--json", "databaseId,conclusion", "--jq",
               '[.[] | select(.conclusion == "success")][0].databaseId'])
    if not rid or not rid.strip() or rid.strip() == "null":
        return None
    jobs = run(["gh", "run", "view", rid.strip(), "--repo", SEAT_GH, "--json", "jobs"])
    try:
        for job in json.loads(jobs or "")["jobs"]:
            if job["name"] == "build-and-push-combined" and job["conclusion"] == "success":
                return parse_time(job["completedAt"]), f"CI run {rid.strip()}, job build-and-push-combined"
    except (ValueError, KeyError):
        pass
    return None


def tag_versions(src, tag):
    """The versions the tag's combined image puts in force, or None when the
    tag has no combined image."""
    docker = src.show(tag, "Dockerfile.combined")
    if not docker:
        return None
    cargo = src.show(tag, "Cargo.toml") or ""
    rbb = re.search(r'rbb-engine\s*=\s*\{[^}]*tag\s*=\s*"([^"]+)"', cargo)
    cc = re.search(r'bridge-card\s*=\s*\{[^}]*tag\s*=\s*"([^"]+)"', cargo)
    cardbot = re.search(r"ARG\s+CARDBOT_IMAGE\s*=\s*(\S+)", docker)
    config = src.show(tag, "src/config.rs") or ""
    card = re.search(r'env_or\("RBB_CARD",\s*"([^"]+)"\)', config)
    image = cardbot.group(1) if cardbot else None
    # The pinned pack (pack.ref, seat releases from the runtime-pack one on):
    # absent on older tags, whose pack came compiled into the engine.
    ref = src.show(tag, "pack.ref") or ""
    rules = re.search(r"^rules_number\s*=\s*(\d+)", ref, re.M)
    return {
        "pack_rules": int(rules.group(1)) if rules else None,
        "pack_origin": "runtime" if rules else None,
        "rbb": rbb.group(1) if rbb else None,
        "convention_card": cc.group(1) if cc else None,
        "card": card.group(1) if card else None,
        "cardbot_image": image,
        "ben": image.rpartition(":")[2] if image and ":" in image else None,
    }


def brill_changes(src, existing):
    """The entries to add for release tags not in the file yet."""
    have = {e.get("seat") for e in existing if e.get("host") == "brill"}
    brill = [e for e in existing if e.get("host") == "brill"]
    # What the dailies played before: the Brill hosts' last entry, or for the
    # first tag the droplet's and hand-kept entries before its day.
    now = in_force(brill) if brill else None
    out = []
    for tag, committed in src.tags():
        v = tag_versions(src, tag)
        if v is None:
            continue
        pub = published(tag)
        if pub:
            when, how = pub
            confidence = "scheduled"
        else:
            when, how = committed, "taken as the tag's commit time: gh gave no CI run"
            confidence = "inferred"
        at = effective(when)
        if now is None:
            now = in_force([e for e in existing if e["date"] < at.date().isoformat()])
        if tag in have:
            now.update({k: v[k] for k in ("rbb", "card", "ben", "pack_rules") if v.get(k)}, seat=tag)
            continue
        common = {
            "date": at.date().isoformat(),
            "confidence": confidence,
            "host": "brill",
            "published_at": utc(when),
            "effective_at": utc(at),
        }
        evidence = (f"rusty-seat-service tag {tag} ({src.where()}): :{tag}-combined and :latest-combined "
                    f"published {utc(when)} ({how}); Brill's hosts pull :latest-combined at 06:15 "
                    f"Europe/Copenhagen and switch after a real /lead answers, so in force from "
                    f"{at.strftime('%Y-%m-%d %H:%M %Z')}. Pins rbb {v['rbb'] or '?'}, convention-card "
                    f"{v['convention_card'] or '?'}; card {v['card'] or '?'} (the image's default); "
                    f"player {v['cardbot_image'] or '?'}")
        if now.get("seat") != tag:
            # Pack-only: the rules moved, the engine and card did not.
            pack_only = bool(v.get("pack_rules") and now.get("pack_rules")
                             and v["pack_rules"] != now["pack_rules"]
                             and v.get("rbb") == now.get("rbb") and v.get("card") == now.get("card"))
            diff = [f"{k} {now.get(k) or '?'} -> {v[k]}" for k in ("rbb", "card", "pack_rules")
                    if v.get(k) and now.get(k) != v[k]]
            label = f"seat {tag} / rbb {v['rbb'] or '?'}"
            if v.get("pack_rules"):
                label += f" / rules {v['pack_rules']}"
            if pack_only:
                label += " (pack-only)"
            entry = {**common, "kind": "bidding", "label": label,
                     "what": f"Brill's hosts: {'pack-only release: ' if pack_only else ''}"
                             f"seat {now.get('seat') or '?'} -> {tag}"
                             + (f"; {'; '.join(diff)}" if diff else ""),
                     "evidence": evidence, "seat": tag}
            entry.update({k: v[k] for k in ("rbb", "card", "pack_rules", "pack_origin") if v.get(k)})
            if pack_only:
                entry["pack_only"] = True
            out.append(entry)
        if v.get("ben") and now.get("ben") != v["ben"]:
            out.append({**common, "kind": "play", "label": f"BEN CardBot {v['ben']}",
                        "what": f"Brill's hosts: card player BEN {now.get('ben') or '?'} -> CardBot {v['ben']} "
                                f"(in the combined image)",
                        "evidence": evidence, "ben": v["ben"]})
        now.update({k: v[k] for k in ("rbb", "card", "ben", "pack_rules") if v.get(k)}, seat=tag)
    return out


def toml_entry(e):
    order = ["date", "kind", "label", "what", "evidence", "confidence", "host", "started_at", "recorded_id",
             "published_at", "effective_at", "rbb", "seat", "card", "ben", "pack_rules", "pack_origin",
             "pack_only"]
    lines = ["", "[[deployment]]"]  # a blank line before each, as the file has
    for k in order:
        if k in e:
            v = e[k]
            lines.append(f"{k} = {str(v).lower()}" if isinstance(v, bool) else f"{k} = {v}" if isinstance(v, int) else f"{k} = {json.dumps(v, ensure_ascii=False)}")
    return "\n".join(lines) + "\n"


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--source", choices=("both", "brill", "droplet"), default="both",
                    help="which hosts to record (default both)")
    ap.add_argument("--seat-repo", default=None,
                    help="rusty-seat-service checkout (default ../rusty-seat-service; GitHub without one)")
    ap.add_argument("--from-json", help="read the droplet's rows from this file instead of the droplet")
    ap.add_argument("--host", default="bridge-droplet")
    ap.add_argument("--deployments", default=os.path.join(ROOT, "probes", "brill-deployments.toml"))
    ap.add_argument("--dry-run", action="store_true", help="print the entries instead of appending them")
    args = ap.parse_args()

    with open(args.deployments, "rb") as f:
        existing = tomllib.load(f).get("deployment", [])
    new, notes = [], []
    if args.source in ("both", "brill"):
        src = SeatSource(args.seat_repo or default_seat_repo())
        got = brill_changes(src, existing)
        new += got
        notes.append(f"Brill hosts: {len(got)} new entries (tags from {src.where()})")
    if args.source in ("both", "droplet"):
        if args.from_json:
            with open(args.from_json, encoding="utf-8") as f:
                rows = json.load(f)["deployments"]
        else:
            rows = fetch(args.host)
        if rows is not None:
            rows = sorted(rows, key=lambda r: r["id"])
            got = changes(rows, existing)
            new += got
            notes.append(f"droplet: {len(rows)} recorded rows, {len(got)} new entries")
    text = "".join(toml_entry(e) for e in new)
    if args.dry_run or not new:
        sys.stdout.write(text)
        print(f"brill_deployments: {'; '.join(notes) or 'nothing read'}"
              f"{' (dry run)' if args.dry_run and new else ''}", file=sys.stderr)
        return
    with open(args.deployments, "a", encoding="utf-8") as f:
        f.write(text)
    tomllib.loads(open(args.deployments, encoding="utf-8").read())  # still valid
    print(f"brill_deployments: {'; '.join(notes)} -> {os.path.relpath(args.deployments)}; "
          f"now run probes/tools/brill_dd_data.py", file=sys.stderr)


if __name__ == "__main__":
    main()
