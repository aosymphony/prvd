// Package aoprovider is THE PROVIDER PROTOCOL FOR GO (ao-prvd docs/md/prvd.md
// §5): a provider program in Go, as prvd_protocol::serve is for Rust.
//
// One process per call: the request is ONE JSON object on stdin; the events
// are JSON Lines on stdout, the last one a `result`; stderr carries free
// diagnostics; the exit code says how it ended (0 ok or warn, 1 failed,
// 2 usage or refused, 3 unsupported, 124 timed out, 130 cancelled).
//
//	func main() {
//		aoprovider.Serve(map[string]any{"provider": "acme-batch"}, aoprovider.Handlers{
//			"invoke": func(r *aoprovider.Request, e *aoprovider.Emitter) aoprovider.Answer {
//				e.Log("starting " + r.Operation)
//				return aoprovider.OK(map[string]any{"job": "J-1"})
//			},
//		})
//	}
//
// A verb without a handler answers unsupported (exit 3); a request that is
// not the protocol's answers refused (exit 2); a handler that panics answers
// failed (exit 1). Standard library only.
package aoprovider

import (
	"encoding/json"
	"fmt"
	"io"
	"os"
	"strings"
)

// Protocol lists the protocol versions this package speaks.
var Protocol = []int{1}

// Unsupported is the exit code of a verb the provider does not offer.
const Unsupported = 3

var exits = map[string]int{"ok": 0, "warn": 0, "failed": 1, "refused": 2, "timeout": 124, "cancelled": 130}

// ConnRef names a connection, never a secret.
type ConnRef struct {
	Type string `json:"type"`
	Name string `json:"name"`
}

// Request is the one JSON object on stdin; unknown fields are ignored.
type Request struct {
	Protocol   int            `json:"protocol"`
	Verb       string         `json:"verb"`
	Point      string         `json:"point,omitempty"`
	Operation  string         `json:"operation,omitempty"`
	Params     map[string]any `json:"params,omitempty"`
	Connection *ConnRef       `json:"connection,omitempty"`
	Run        map[string]any `json:"run,omitempty"`
	Attach     *bool          `json:"attach,omitempty"`
	Handle     string         `json:"handle,omitempty"`
	From       *uint64        `json:"from,omitempty"`
	Follow     bool           `json:"follow,omitempty"`
	Kind       string         `json:"kind,omitempty"`
}

// ErrorInfo is an error of a result: a message id of the catalogue and its text.
type ErrorInfo struct {
	ID      string `json:"id"`
	Message string `json:"message"`
}

// Answer is what a handler returns.
type Answer struct {
	Outcome string
	Outputs map[string]any
	Error   *ErrorInfo
	Data    any
	Handle  string
}

// OK answers ok with outputs.
func OK(outputs map[string]any) Answer { return Answer{Outcome: "ok", Outputs: outputs} }

// Warn answers done with a warning.
func Warn(outputs map[string]any) Answer { return Answer{Outcome: "warn", Outputs: outputs} }

// Failed answers failed with a message id and its text.
func Failed(id, message string) Answer {
	return Answer{Outcome: "failed", Error: &ErrorInfo{ID: id, Message: message}}
}

// Handler answers one verb.
type Handler func(r *Request, e *Emitter) Answer

// Handlers maps a verb to its handler.
type Handlers map[string]Handler

// Emitter writes the events of one call, each a line.
type Emitter struct{ w io.Writer }

// NewEmitter writes to w.
func NewEmitter(w io.Writer) *Emitter { return &Emitter{w: w} }

func (e *Emitter) event(v map[string]any) {
	b, _ := json.Marshal(v)
	fmt.Fprintf(e.w, "%s\n", b)
	if f, ok := e.w.(*os.File); ok {
		_ = f.Sync()
	}
}

// Log writes a log line (stream "out" or "err").
func (e *Emitter) Log(line string) { e.event(map[string]any{"event": "log", "stream": "out", "line": line}) }

// Progress writes a progress event (0–100).
func (e *Emitter) Progress(pct int, msg string) {
	if pct < 0 {
		pct = 0
	}
	if pct > 100 {
		pct = 100
	}
	v := map[string]any{"event": "progress", "pct": pct}
	if msg != "" {
		v["msg"] = msg
	}
	e.event(v)
}

// Output writes one output.
func (e *Emitter) Output(key, value string) {
	e.event(map[string]any{"event": "output", "key": key, "value": value})
}

func (e *Emitter) result(a Answer, code int) int {
	v := map[string]any{"event": "result", "outcome": a.Outcome, "exit": code}
	if a.Handle != "" {
		v["handle"] = a.Handle
	}
	if len(a.Outputs) > 0 {
		v["outputs"] = a.Outputs
	}
	if a.Error != nil {
		v["error"] = a.Error
	}
	if a.Data != nil {
		v["data"] = a.Data
	}
	e.event(v)
	return code
}

func validate(r *Request) string {
	if r.Protocol != 1 {
		return fmt.Sprintf("protocol %d is not spoken here (speaks %v)", r.Protocol, Protocol)
	}
	need := map[string][]string{"invoke": {"point", "operation"}, "status": {"handle"}, "cancel": {"handle"}, "logs": {"handle"}, "check": {"connection"}, "list": {"kind"}}
	switch r.Verb {
	case "describe", "check", "invoke", "status", "cancel", "logs", "list":
	default:
		return fmt.Sprintf("verb %q is none of describe, check, invoke, status, cancel, logs, list", r.Verb)
	}
	for _, k := range need[r.Verb] {
		empty := map[string]bool{"point": r.Point == "", "operation": r.Operation == "", "handle": r.Handle == "", "connection": r.Connection == nil, "kind": r.Kind == ""}[k]
		if empty {
			a := "a "
			if k == "operation" {
				a = "an "
			}
			return r.Verb + " needs " + a + k
		}
	}
	return ""
}

// Handle runs one call: text the request; returns the exit code.
func Handle(text string, describe map[string]any, h Handlers, e *Emitter) (code int) {
	var r Request
	dec := json.NewDecoder(strings.NewReader(strings.TrimSpace(text)))
	if err := dec.Decode(&r); err != nil {
		return e.result(Failed("PRVD0002E", "the request is not one JSON object of the protocol: "+err.Error()).with("refused"), 2)
	}
	if bad := validate(&r); bad != "" {
		return e.result(Failed("PRVD0002E", bad).with("refused"), 2)
	}
	fn, ok := h[r.Verb]
	if !ok && r.Verb == "describe" {
		d := map[string]any{}
		for k, v := range describe {
			d[k] = v
		}
		d["protocol"] = Protocol
		return e.result(Answer{Outcome: "ok", Data: d}, 0)
	}
	if !ok {
		return e.result(Failed("PRVD0002E", r.Verb+" is not supported by this provider").with("refused"), Unsupported)
	}
	defer func() {
		if p := recover(); p != nil {
			code = e.result(Failed("PRVD0006E", fmt.Sprint(p)), 1)
		}
	}()
	a := fn(&r, e)
	if a.Outcome == "" {
		a.Outcome = "ok"
	}
	c, known := exits[a.Outcome]
	if !known {
		a, c = Failed("PRVD0006E", "unknown outcome "+a.Outcome), 1
	}
	return e.result(a, c)
}

func (a Answer) with(outcome string) Answer { a.Outcome = outcome; return a }

// Serve reads the request from stdin, runs its handler, writes the events and exits.
func Serve(describe map[string]any, h Handlers) {
	b, _ := io.ReadAll(os.Stdin)
	os.Exit(Handle(string(b), describe, h, NewEmitter(os.Stdout)))
}
