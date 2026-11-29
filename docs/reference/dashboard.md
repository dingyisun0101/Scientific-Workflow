# Dashboard feature

scientific-workflow 0.18.0; Linux; Rust 1.97+.

Independent terminal socket visualizer. It has no execution-library or storage dependency and may attach/detach while the engine continues.

Run workflow-dashboard SOCKET. q detaches; p pauses; r resumes; c cancels; PageUp/PageDown navigate recent tasks. Disconnection shows the last observation without claiming liveness.

The complete architecture, migration and application guides are in the
[repository documentation](https://github.com/dingyisun0101/Scientific-Workflow/blob/main/docs/README.md).

See [feature selection](../migration-0.18.md).
