# Client feature

scientific-workflow 0.18.0; Linux; Rust 1.97+.

Reconnectable socket-only RunClient with status, event replay, wait, pause, resume and cancel. Closing a client never owns or cancels execution.

Each request reconnects independently; retain the last event cursor when polling. Enable `client` with defaults disabled; it compiles only the protocol and Serde dependencies.

The complete architecture, migration and application guides are in the
[repository documentation](https://github.com/dingyisun0101/Scientific-Workflow/blob/main/docs/README.md).

See [feature selection](../migration-0.18.md).
