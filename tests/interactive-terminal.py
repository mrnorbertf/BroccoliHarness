"""Drive a terminal command by waiting for each prompt before sending keys."""

import errno
import fcntl
import json
import os
import pty
import select
import signal
import struct
import sys
import termios
import time


columns, command, *args = sys.argv[1:]
steps = json.load(sys.stdin)
pid, terminal = pty.fork()
if pid == 0:
    fcntl.ioctl(0, termios.TIOCSWINSZ, struct.pack("HHHH", 24, int(columns), 0, 0))
    os.execv(command, [command, *args])

deadline = time.monotonic() + 30
pending = b""
status = None


def read_output():
    remaining = max(0, deadline - time.monotonic())
    if not select.select([terminal], [], [], remaining)[0]:
        raise TimeoutError("Terminal command did not finish in time")
    try:
        output = os.read(terminal, 65536)
    except OSError as error:
        if error.errno != errno.EIO:
            raise
        return b""
    sys.stdout.buffer.write(output)
    sys.stdout.buffer.flush()
    return output


try:
    for prompt, keys in steps:
        marker = prompt.encode()
        while marker not in pending:
            output = read_output()
            if not output:
                raise RuntimeError(f"Terminal command exited before displaying {prompt!r}")
            pending += output
        pending = pending.partition(marker)[2]
        os.write(terminal, keys.encode())
    while read_output():
        pass
    _, status = os.waitpid(pid, 0)
finally:
    if status is None:
        try:
            os.killpg(pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        os.waitpid(pid, 0)
    os.close(terminal)

exit_code = os.waitstatus_to_exitcode(status)
sys.exit(exit_code if exit_code >= 0 else 128 - exit_code)
