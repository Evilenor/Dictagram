#!/bin/bash
# Runs inside the test VM (see vm.py): fetches the host's next command, runs it, sends back what
# it printed. Close the terminal or press Ctrl+C to stop.
host=http://10.0.2.2:8765
export DISPLAY="${DISPLAY:-:0}"
mkdir -p ~/dg
echo "Waiting for commands from the host. Leave this terminal open."
while true; do
    wget -qO /tmp/dg-cmd.sh "$host/next" 2>/dev/null
    if [ -s /tmp/dg-cmd.sh ]; then
        id=$(head -n1 /tmp/dg-cmd.sh | cut -d: -f2)
        # no stdin: a command that asks something must not swallow this script, which may be piped in
        bash /tmp/dg-cmd.sh </dev/null >/tmp/dg-out.txt 2>&1
        echo "[exit $?]" >>/tmp/dg-out.txt
        wget -qO /dev/null --post-file=/tmp/dg-out.txt "$host/out/$id"
    fi
    sleep 0.5
done
