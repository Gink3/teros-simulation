"""One sleeping Rust process per private campaign server."""
import json
import subprocess


class Worker:
    def __init__(self, exe):
        self.exe = exe
        self.child = None

    def close(self):
        if self.child is None:
            return
        child, self.child = self.child, None
        child.stdin.close()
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
