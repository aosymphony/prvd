#!/usr/bin/env python3
"""A provider program for the scenario test-provider: answers the protocol as
the conformance kit requires; with AO_TEST_BREAK=1 it takes a bad request."""
import json
import os
import sys

r = json.loads(sys.stdin.read())


def res(o, e, **k):
    print(json.dumps(dict(event="result", outcome=o, exit=e, **k)))
    sys.exit(e)


if r.get("protocol") != 1 and os.environ.get("AO_TEST_BREAK") != "1":
    res("refused", 2, error={"id": "PRVD0002E", "message": "protocol %r" % r.get("protocol")})
v = r["verb"]
if v == "describe":
    res("ok", 0, data={"provider": "acme", "protocol": [1]})
if v == "check":
    res("ok", 0)
if v == "invoke":
    print(json.dumps({"event": "progress", "pct": 50}))
    res("ok", 0, outputs={"job": "J-1"})
res("refused", 3, error={"id": "PRVD0002E", "message": v + " is not supported"})
