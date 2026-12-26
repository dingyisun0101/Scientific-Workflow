"""Compare three completed oscillator runs through the Python artifact SDK."""
import json
import sys
from pathlib import Path

from scientific_workflow import RecordingReader, open_run
from scientific_workflow.dependencies import Dependencies


def read(handle_file, preparation, evolution, precision="f64"):
    handle = json.loads(Path(handle_file).read_bytes())
    archive = open_run(handle["storage"], handle["run_id"])
    assert archive.manifest["outcome"] == "completed"
    tasks = {}
    for key in archive.manifest["artifacts"]:
        if key.endswith("/workflow-result.json"):
            receipt = json.loads(b"".join(archive.artifact(key).chunks()))
            assert receipt["format"] == "scientific-workflow-task-result.v4"
            tasks[receipt["workload"]["execution_unit"]] = receipt
    assert set(tasks) == {"initial", "oscillator"}
    deps = Dependencies([{"phase": "prepare", "tasks": [tasks["initial"]]},
                         {"phase": "evolve", "tasks": [tasks["oscillator"]]}])
    result = deps.calculations().one()
    initial = result.result()
    envelope = json.loads(b"".join(result.artifacts().artifact("result.json").chunks()))
    assert envelope["compute"]["adapter"] == preparation
    assert envelope["compute"]["precision"] == precision
    assert "final_iteration" not in tasks["initial"]["workload"]["members"][0]
    trajectory = deps.recordings().one()
    position = list(trajectory.series("position", "position"))
    energy = list(trajectory.series("energy", "energy"))
    assert [i for i, _ in position] == [0, 3, 6, 9, 12, 15, 18, 20]
    assert [i for i, _ in energy] == [0, 4, 8, 12, 16, 20]
    assert trajectory.latest("position", "position") == position[-1][1]
    assert trajectory.final_iteration == 20
    compute = RecordingReader(trajectory.artifacts()).terminal_metadata["compute"]
    assert compute["adapter"] == evolution
    assert compute["precision"] == precision
    if evolution == "staged-suite":
        assert compute["plans"][0]["placement"] == "cpu"
        assert compute["plans"][0]["runs"] == [
            {"confirmed_steps": 20, "valid": True, "start": 0}
        ]
    return envelope["seeds"], initial, position, energy


if __name__ == "__main__":
    native, staged, mixed = sys.argv[1:]
    reference = read(native, "native", "native")
    assert reference == read(staged, "staged-suite", "staged-suite")
    assert reference == read(mixed, "native", "staged-suite")
    print("All seed records, initial states and 14 samples matched across the three runs.")
