#!/usr/bin/env python3
"""Run manually on macOS. The packaged app briefly captures the pointer during the probes."""
from pathlib import Path
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
APP = ROOT / "dist/AgentAim.app/Contents/MacOS/AgentAim"
ARGS = [APP, "--target-seed", "42", "--idle-seconds", "2", "-sensitivityProfile", "valorant",
        "-sensitivityValue", "0.327", "-mouseDPI", "800", "-autoStartOnAgentWork", "NO"]


def require(output, *values):
    for value in values:
        if value not in output.splitlines():
            raise RuntimeError(f"Missing {value!r} in\n{output}")


def main():
    preview = ROOT / "dist/preview"
    output = subprocess.check_output([*ARGS, "--probe-round-trip", preview], timeout=15, text=True)
    print(output, flush=True)
    require(output, "action=beginRound playing=true shots=30",
            "afterEsc=false passthrough=true visible=false", "historyVisible=true",
            "microFixed=true retained=true aligned=true", "microFirst=1/2 hits=2/3",
            "microVisible=1 marker=true", "geometryStable=true", "appearanceChanged=true",
            "historyCount=1", "historySamples=30", "settingsPanelValue=1.040454545")
    if output.count("settingsPanelDistance=49.9 cm/360") != 3 or output.count("settingsPanelValue=0.327") != 2:
        raise RuntimeError("Sensitivity conversion drift")

    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "trace"
        with subprocess.Popen([*ARGS, "--probe-ui", path, "--probe-dwell"]) as process:
            try:
                time.sleep(13)
            finally:
                if process.poll() is None:
                    process.terminate()
                    try:
                        process.wait(timeout=3)
                    except subprocess.TimeoutExpired:
                        process.kill()
        trace = path.read_text()
        frames = {part.split("]")[0]: "\n".join(line.strip() for line in part.splitlines())
                  for part in trace.split("[")[1:]}
        require(frames["at1s"], "cursorSource=replay", "progressState=filling",
                "progressAnimationActive=true", "canvasFrame=80x80", "ringFrame=56x56",
                "ringPadding=12", "ignoresMouseEvents=true", "overlayAllocated=false")
        require(frames["at2s"], "progressState=waitingForEntry", "progressAnimationActive=false")
        require(frames["at8s"], "isPlaying=true", "overlayWindowVisible=true", "overlayPassthrough=true",
                "shots=0", "targetCount=3", "dwellRing=nil")
        require(frames["at12s"], "isPlaying=false", "overlayWindowVisible=false", "dwellRing=nil")
        print("Dwell replay passed: filling, reset, confirmed, idle release")


if __name__ == "__main__":
    main()
