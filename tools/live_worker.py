"""One sleeping Rust process per private campaign server."""
import json
import os
import subprocess


def setting(name, default, low, high):
    value = int(os.environ.get(name, default))
    if not low <= value <= high:
        raise ValueError(f"{name} must be between {low} and {high}")
    return value


class Worker:
    def __init__(self, exe):
        self.exe = exe
        self.nice = setting("TEROS_LIVE_NICE", 5, 0, 19)
        self.child = None

    def close(self):
        if self.child is None:
            return
        child, self.child = self.child, None
        try:
            child.stdin.close()
        except BrokenPipeError:
            pass
        try:
            child.wait(timeout=5)
        except subprocess.TimeoutExpired:
            child.kill()
            child.wait()
        child.stdout.close()

    def request(self, **command):
        if self.child is None or self.child.poll() is not None:
            self.close()
            self.child = subprocess.Popen([self.exe, "daemon"], stdin=subprocess.PIPE,
                                          stdout=subprocess.PIPE, text=True, bufsize=1)
            # Reduce contention with the renderer. Never raise inherited priority.
            if self.nice and hasattr(os, "setpriority") and isinstance(self.child.pid, int):
                try:
                    if os.getpriority(os.PRIO_PROCESS, self.child.pid) < self.nice:
                        os.setpriority(os.PRIO_PROCESS, self.child.pid, self.nice)
                except (ProcessLookupError, PermissionError):
                    pass
        try:
            self.child.stdin.write(json.dumps(command, default=str) + "\n")
            self.child.stdin.flush()
            reply = self.child.stdout.readline()
            if not reply:
                raise OSError("Simulation worker stopped")
            result = json.loads(reply)
        except (OSError, ValueError):
            self.close()
            raise
        if result.get("ok") is not True:
            raise ValueError(result.get("error", "Simulation refused the request"))
        return result
