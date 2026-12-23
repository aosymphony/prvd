"""Unit tests of ao_provider (python3 -m unittest sdk/python/test_ao_provider.py)."""

import io
import json
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ao_provider  # noqa: E402


def run(req, handlers=None, describe=None):
    out = io.StringIO()
    code = ao_provider.handle(req if isinstance(req, str) else json.dumps(req), describe, handlers or {}, ao_provider.Emitter(out))
    return code, [json.loads(l) for l in out.getvalue().splitlines()]


class Protocol(unittest.TestCase):
    def test_describe_answers_the_manifest_and_the_protocol(self):
        code, ev = run({"protocol": 1, "verb": "describe"}, describe={"provider": "acme"})
        self.assertEqual(code, 0)
        self.assertEqual(ev, [{"event": "result", "outcome": "ok", "exit": 0, "data": {"provider": "acme", "protocol": [1]}}])

    def test_invoke_streams_events_and_ends_in_a_result(self):
        def invoke(req, out):
            out.log("go " + req["operation"])
            out.progress(150, "more than all")
            out.output("job", "J-1")
            return ao_provider.ok(outputs={"job": "J-1"})

        code, ev = run({"protocol": 1, "verb": "invoke", "point": "wfen.runner", "operation": "run"}, {"invoke": invoke})
        self.assertEqual(code, 0)
        self.assertEqual([e["event"] for e in ev], ["log", "progress", "output", "result"])
        self.assertEqual(ev[1]["pct"], 100)
        self.assertEqual(ev[-1]["outputs"], {"job": "J-1"})

    def test_what_is_refused_unsupported_or_failed(self):
        self.assertEqual(run("not json")[0], 2)
        self.assertEqual(run({"protocol": 9, "verb": "describe"})[0], 2)
        code, ev = run({"protocol": 1, "verb": "invoke", "point": "p"})
        self.assertEqual((code, ev[-1]["error"]["message"]), (2, "invoke needs an operation"))
        code, ev = run({"protocol": 1, "verb": "cancel", "handle": "h"})
        self.assertEqual((code, ev[-1]["outcome"]), (3, "refused"))

        def boom(req, out):
            raise RuntimeError("the system said no")

        code, ev = run({"protocol": 1, "verb": "check", "connection": {"type": "sap", "name": "PRD"}}, {"check": boom})
        self.assertEqual((code, ev[-1]["outcome"], ev[-1]["error"]["message"]), (1, "failed", "RuntimeError: the system said no"))
        code, ev = run({"protocol": 1, "verb": "check", "connection": {"type": "sap", "name": "PRD"}}, {"check": lambda r, o: ao_provider.failed("ACME1001E", "logon refused")})
        self.assertEqual((code, ev[-1]["error"]["id"]), (1, "ACME1001E"))


if __name__ == "__main__":
    unittest.main()
