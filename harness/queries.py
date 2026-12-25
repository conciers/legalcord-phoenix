"""Runs every query the feature pack makes on a real SQLite with rows shaped like Discord's cache.

python harness/queries.py <queries.json>, which the features stand-in writes.
"""
import json
import sqlite3
import sys

G, C, D, V, ANN, BOB, ME = 777000000000000001, 555000000000000001, 555000000000000002, 555000000000000003, 200200000000000001, 200200000000000002, 100100000000000001
db = sqlite3.connect(":memory:")
for table in "guilds channels users members messages relationships user_settings_proto".split():
    db.execute(f"CREATE TABLE {table} (k TEXT PRIMARY KEY NOT NULL, v BLOB NOT NULL)")


def put(table, ids, row):
    key = ids if isinstance(ids, str) else ":".join(f"{part:020}" for part in ids)
    db.execute(f"INSERT INTO {table} VALUES (?, ?)", (key, json.dumps(row).encode()))


put("guilds", [G], {"properties": {"name": "Rustaceans", "owner_id": str(ANN)}})
put("channels", [G, C], {"id": str(C), "type": 0, "nsfw": True, "name": "general"})
put("channels", [G, V], {"id": str(V), "type": 2, "nsfw": False, "name": "Lounge"})
put("channels", [G, 50], {"id": "50", "type": 4, "nsfw": False, "name": "Talk"})
put("channels", [0, D], {"id": str(D), "type": 1, "nsfw": False, "recipient_ids": [str(ANN)], "last_message_id": "9"})
put("channels", [0, 600], {"id": "600", "type": 3, "nsfw": False, "recipient_ids": [str(ANN), str(BOB)]})
for user in (ANN, BOB):
    put("users", [user], {"id": str(user), "username": "xa", "avatar": "hash"})
    put("members", [G, user], {"roles": ["9001"], "avatar": None})
put("members", [G, ME], {"roles": ["9002"]})
put("messages", [D, 9], {"content": "see you then", "author": {"id": str(ANN)}})
for at, author in enumerate((ANN, ME, BOB)):
    put("messages", [C, 100 + at], {"content": "x", "author": {"id": str(author)}})
put("relationships", [ANN], {"id": str(ANN), "type": 1})
put("user_settings_proto", "settings.preloaded", {"x": 1})

empty = 0
for query in json.load(open(sys.argv[1], encoding="utf-8")):
    values = {1: [f"{G:020}:{ANN:020}"], 2: [f"{ANN:020}", str(ANN)]}.get(query.count("?"), [])
    if "LIKE ?1" in query:
        values = ["%a%", "a"]
    rows = db.execute(query, values).fetchall()
    print(len(rows), "rows", str(rows[:1])[:90], "<-", query[:100])
    empty += not rows
print("queries without rows:", empty)
sys.exit(empty > 0)
