"""THE PROVIDER PROTOCOL FOR PYTHON (ao-prvd docs/md/prvd.md §5): a provider
program in Python, as `prvd_protocol::serve` is for Rust.

One process per call: the request is ONE JSON object on stdin; the events
are JSON Lines on stdout, the last one a `result`; stderr carries free
diagnostics; the exit code says how it ended (0 ok or warn, 1 failed,
2 usage or refused, 3 unsupported, 124 timed out, 130 cancelled).

    import ao_provider

    def invoke(req, out):
        out.log("starting " + req["operation"])
        out.progress(50, "half way")
        out.output("job", "J-1")
        return ao_provider.ok(outputs={"job": "J-1"})

    ao_provider.serve(
        describe={"provider": "acme-batch", "protocol": [1], "points": {"wfen.runner": 1}},
        handlers={"invoke": invoke},
    )

A verb without a handler answers `unsupported` (exit 3); a request that is
not the protocol's answers `refused` (exit 2); a handler that raises answers
`failed` with the exception's text (exit 1). Standard library only.
"""

import json
import sys

PROTOCOL = [1]
VERBS = ("describe", "check", "invoke", "status", "cancel", "logs", "list")
EXIT = {"ok": 0, "warn": 0, "failed": 1, "refused": 2, "timeout": 124, "cancelled": 130}
UNSUPPORTED = 3


class Emitter:
    """Writes the events of one call, each a line, flushed as it comes."""

    def __init__(self, stream=None):
        self.stream = stream if stream is not None else sys.stdout

    def _event(self, ev):
        self.stream.write(json.dumps(ev, separators=(",", ":"), ensure_ascii=False) + "\n")
        self.stream.flush()

    def log(self, line, stream="out"):
        self._event({"event": "log", "stream": stream, "line": str(line)})

    def progress(self, pct, msg=""):
        ev = {"event": "progress", "pct": max(0, min(100, int(pct)))}
        if msg:
            ev["msg"] = str(msg)
        self._event(ev)

    def output(self, key, value):
        self._event({"event": "output", "key": str(key), "value": str(value)})

    def result(self, outcome, outputs=None, error=None, data=None, handle=None, exit_code=None):
        ev = {"event": "result", "outcome": outcome, "exit": EXIT[outcome] if exit_code is None else exit_code}
        if handle:
            ev["handle"] = handle
        if outputs:
            ev["outputs"] = outputs
        if error:
            ev["error"] = error
        if data is not None:
            ev["data"] = data
        self._event(ev)
        return ev["exit"]


def ok(outputs=None, data=None, handle=None):
    """A handler's answer: ok."""
    return {"outcome": "ok", "outputs": outputs, "data": data, "handle": handle}


def warn(outputs=None, data=None):
    """A handler's answer: done, with a warning."""
    return {"outcome": "warn", "outputs": outputs, "data": data}


def failed(msg_id, message, outputs=None):
    """A handler's answer: failed, with a message id of the catalogue and its text."""
    return {"outcome": "failed", "outputs": outputs, "error": {"id": msg_id, "message": message}}


def validate(req):
    """The rules of a request a provider relies on; returns the problem or None."""
    if not isinstance(req, dict):
        return "the request is not one JSON object"
    if req.get("protocol") not in PROTOCOL:
        return "protocol %r is not spoken here (speaks %r)" % (req.get("protocol"), PROTOCOL)
    verb = req.get("verb")
    if verb not in VERBS:
        return "verb %r is none of %s" % (verb, ", ".join(VERBS))
    need = {"invoke": ("point", "operation"), "status": ("handle",), "cancel": ("handle",), "logs": ("handle",), "check": ("connection",), "list": ("kind",)}
    for key in need.get(verb, ()):
        if req.get(key) in (None, ""):
            return "%s needs %s" % (verb, "a " + key if key != "operation" else "an operation")
    return None


def handle(text, describe, handlers, out):
    """One call: `text` the request; returns the exit code."""
    try:
        req = json.loads(text.strip())
    except ValueError as e:
        out.log("the request is not JSON: %s" % e, stream="err")
        return out.result("refused", error={"id": "PRVD0002E", "message": "the request is not one JSON object of the protocol: %s" % e})
    bad = validate(req)
    if bad:
        return out.result("refused", error={"id": "PRVD0002E", "message": bad})
    verb = req["verb"]
    if verb == "describe" and "describe" not in handlers:
        return out.result("ok", data=dict(describe or {}, protocol=PROTOCOL))
    fn = handlers.get(verb)
    if fn is None:
        return out.result("refused", error={"id": "PRVD0002E", "message": "%s is not supported by this provider" % verb}, exit_code=UNSUPPORTED)
    try:
        ans = fn(req, out) or {"outcome": "ok"}
    except Exception as e:  # a handler's failure is a failed call, never a crash without a result
        return out.result("failed", error={"id": "PRVD0004E", "message": "%s: %s" % (type(e).__name__, e)})
    return out.result(ans.get("outcome", "ok"), outputs=ans.get("outputs"), error=ans.get("error"), data=ans.get("data"), handle=ans.get("handle"))


def serve(describe=None, handlers=None, stdin=None, stdout=None):
    """Read the request from stdin, run its handler, write the events, exit."""
    text = (stdin if stdin is not None else sys.stdin).read()
    code = handle(text, describe, handlers or {}, Emitter(stdout))
    sys.exit(code)
