package aoprovider

import (
	"bytes"
	"encoding/json"
	"strings"
	"testing"
)

func run(t *testing.T, req string, h Handlers) (int, []map[string]any) {
	t.Helper()
	var b bytes.Buffer
	code := Handle(req, map[string]any{"provider": "acme"}, h, NewEmitter(&b))
	var ev []map[string]any
	for _, l := range strings.Split(strings.TrimSpace(b.String()), "\n") {
		var m map[string]any
		if err := json.Unmarshal([]byte(l), &m); err != nil {
			t.Fatalf("not an event: %q", l)
		}
		ev = append(ev, m)
	}
	return code, ev
}

func TestDescribeAndInvoke(t *testing.T) {
	code, ev := run(t, `{"protocol":1,"verb":"describe"}`, nil)
	if code != 0 || ev[0]["data"].(map[string]any)["provider"] != "acme" {
		t.Fatalf("describe: %d %v", code, ev)
	}
	code, ev = run(t, `{"protocol":1,"verb":"invoke","point":"wfen.runner","operation":"run"}`, Handlers{
		"invoke": func(r *Request, e *Emitter) Answer { e.Log("go " + r.Operation); e.Progress(120, ""); return OK(map[string]any{"job": "J-1"}) },
	})
	if code != 0 || len(ev) != 3 || ev[1]["pct"].(float64) != 100 || ev[2]["outputs"].(map[string]any)["job"] != "J-1" {
		t.Fatalf("invoke: %d %v", code, ev)
	}
}

func TestRefusedUnsupportedFailed(t *testing.T) {
	if c, _ := run(t, `nonsense`, nil); c != 2 {
		t.Fatalf("not json: %d", c)
	}
	if c, ev := run(t, `{"protocol":1,"verb":"invoke","point":"p"}`, nil); c != 2 || ev[0]["error"].(map[string]any)["message"] != "invoke needs an operation" {
		t.Fatalf("invoke without an operation: %d %v", c, ev)
	}
	if c, _ := run(t, `{"protocol":1,"verb":"cancel","handle":"h"}`, nil); c != Unsupported {
		t.Fatalf("unsupported: %d", c)
	}
	c, ev := run(t, `{"protocol":1,"verb":"check","connection":{"type":"sap","name":"PRD"}}`, Handlers{
		"check": func(r *Request, e *Emitter) Answer { panic("the system said no") },
	})
	if c != 1 || ev[0]["outcome"] != "failed" || ev[0]["error"].(map[string]any)["id"] != "PRVD0006E" {
		t.Fatalf("panic: %d %v", c, ev)
	}
}
