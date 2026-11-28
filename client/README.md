# scientific-workflow-client

Version 0.1.0; Linux; Rust 1.97+.

Reconnectable socket-only RunClient with status, event replay, wait, pause, resume and cancel. Closing a client never owns or cancels execution.

Each request reconnects independently; retain the last event cursor when polling. It depends only on the protocol package.

The complete architecture, migration and application guides are in the
[repository documentation](https://github.com/dingyisun0101/Scientific-Workflow/blob/main/docs/README.md).
