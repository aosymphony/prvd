#!/bin/sh
# A STAND-IN EXTERNAL PROVIDER PROGRAM for prvd's tests and scenarios (never
# a real system): it speaks the provider protocol — one JSON request on
# stdin, JSON Lines events on stdout, the exit code — and answers
#   describe                      the provider acme, protocol 1
#   invoke, operation probe       reachable; "not reachable" (PRVD0005E, exit 1)
#                                 while a file `system-down` lies beside bin/
#   list jobs                     two jobs
#   list snapshots                one snapshot
#   list instances, every other   not offered (PRVD0004E, exit 3)
# The connection a request names (by reference) is said back, so a test sees
# that it arrived and that no secret did.
req=$(cat)
here=$(dirname "$0")
conn=$(printf '%s' "$req" | sed -n 's/.*"connection":{"type":"\([^"]*\)","name":"\([^"]*\)"}.*/\1\/\2/p')
[ -n "$conn" ] || conn=none
case "$req" in
  *'"verb":"describe"'*)
    echo '{"event":"result","outcome":"ok","exit":0,"data":{"provider":"acme","protocol":[1]}}'; exit 0 ;;
  *'"verb":"invoke"'*'"operation":"probe"'*)
    if [ -e "$here/../system-down" ]; then
      echo '{"event":"result","outcome":"failed","exit":1,"error":{"id":"PRVD0005E","message":"the system is not reachable: the stand-in scheduler is down"},"data":{"reachable":false}}'; exit 1
    fi
    echo '{"event":"log","stream":"out","line":"asking the stand-in scheduler"}'
    echo "{\"event\":\"result\",\"outcome\":\"ok\",\"exit\":0,\"data\":{\"reachable\":true,\"detail\":\"the stand-in scheduler answers (connection $conn)\"}}"; exit 0 ;;
  *'"verb":"list"'*'"kind":"jobs"'*)
    echo "{\"event\":\"result\",\"outcome\":\"ok\",\"exit\":0,\"data\":{\"kind\":\"jobs\",\"items\":[{\"id\":\"J-1\",\"name\":\"nightly-load\",\"state\":\"running\",\"connection\":\"$conn\"},{\"id\":\"J-2\",\"name\":\"month-end\",\"state\":\"queued\",\"connection\":\"$conn\"}]}}"; exit 0 ;;
  *'"verb":"list"'*'"kind":"snapshots"'*)
    echo '{"event":"result","outcome":"ok","exit":0,"data":{"kind":"snapshots","items":[{"id":"S-1","name":"before-upgrade","state":"kept"}]}}'; exit 0 ;;
  *)
    echo '{"event":"result","outcome":"refused","exit":3,"error":{"id":"PRVD0004E","message":"the provider does not offer it"}}'; exit 3 ;;
esac
