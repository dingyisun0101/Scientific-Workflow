# Storage and artifact contracts

`runtime.json.storage` selects an authoritative destination. A study/campaign
folder is input only. The manifest replicates its input hierarchy under `inputs/`
and records the frozen executable view, reproduction closure, results, and roles.
Backends store immutable SHA-256 content objects and authoritative JSON records;
use artifact APIs rather than assuming a remote folder behaves like a POSIX path.
See [logical/physical layout](output-layout.md).

```json
{"backend":"filesystem","root":"/absolute/local-or-mounted-network/results"}
```

The filesystem adapter requires ordinary atomic create/rename, file and directory
sync, and hardlink support. Validate those semantics on the actual network mount.
Storage and local workspace roots must be absolute, disjoint, and outside input.

```json
{"backend":"https","endpoint":"https://storage.example/workflow","credential_profile":"/external/profiles/storage.json"}
```

This requires a **writable Workflow Object API v1**, not an ordinary file website:
GET `v1/capabilities` returns `protocol: "scientific-workflow-object.v1"` and true
`create_only`, `replace`, `read`, `delete`, `list`; GET/PUT/DELETE `v1/objects/KEY`
read, replace/create, and remove; GET `v1/objects?prefix=PREFIX` lists keys as a JSON
array. Create-only PUT sends `If-None-Match: *`, and collision returns 409/412.
404 means missing; 401/403 means credentials/permissions. Redirects are rejected.
An external profile contains `bearer_token` and optional `ca_certificate` PEM path.
The bearer profile is reread for requests so credentials may rotate externally.

```json
{"backend":"gdrive","folder_id":"GOOGLE_NATIVE_FOLDER_ID","credential_profile":"/external/profiles/drive.json"}
```

Drive uses native binary files, stable generated file IDs, appProperties logical
keys, pagination, OAuth, and resumable 8 MiB upload chunks with offset recovery.
It does not use the local desktop sync folder. The selected folder must be writable.
An external profile contains either `access_token` or
`refresh_token`, `client_id`, and `client_secret`. Workflow exchanges refresh tokens
and refreshes cached access tokens before expiry; changed profiles are reloaded.
Grant suitable Drive access to that folder outside Workflow. Tokens and client
secrets are never copied into captured configuration. Profile references are
retained, so replay on another host must bind suitable external credentials.
Drive does not provide a global transactional create-if-absent primitive: duplicate
logical claims are detected and rejected; coordinate destination ownership rather
than running unrelated maintenance/writers against the same folder unchecked.
Unpublished staging uploads may require provider-side cleanup after abrupt loss.

All uploads require authoritative length/hash readback before task success. Shared
content is addressed by digest. Publication pins and a maintenance fence protect
in-flight shared objects during retention. Transient transfer faults retry;
sustained faults close the storage safety gate. Recovery requires explicit resume.

The workspace budget includes capture and local task data. Native recording chunks
stream with bounded queues and synchronous transfer backpressure; remote named
inputs can stream without a full local copy. Programs writing arbitrary local
files must honor their declared workspace budget; periodic checks fail excess use.
Committed terminal caches are evicted into verified pointers. Managed readers
stream verification through EOF; materializations enforce an explicit byte bound
and hold a lease until all readers/mmap consumers finish.

Qualification uses a local TLS object-service emulator and a native Drive API
emulator, including lost upload acknowledgement. Live Drive credentials are not
required by the suite; actual account permissions, quotas, and network-mount
semantics must be checked in the deployment environment.
