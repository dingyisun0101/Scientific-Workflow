# Upgrade implementation pass

The current pass implements the fully breaking architecture approved in the user
review: split configuration; explicit interfaces; independent socket engine and
dashboard; serial campaigns; task-granular recovery; frozen reproduction capture;
verified interchangeable storage including native Drive; standard sealing; and UTC
run identities independent of science. The user authorized implementation,
extensive testing, documentation, and agent-instruction updates together.

[Migration](migration.md) defines application changes. [Architecture](target-architecture.md)
defines module ownership. [Tests](tests.md) defines reproducible checks. The subsequent user instruction authorizes refreshing all dependencies, bumping
package versions and publishing the public Rust packages to crates.io. The subsequent migration-readiness instruction authorizes committing/pushing the
0.17 source and documentation, publishing Python companion 0.7.0, and running a
bounded Fandong migration pilot. Debug artifacts must be removed afterward. Earlier September pass restrictions are superseded by the current
instructions. [upstream.md](../upstream.md) records the refreshed dependency set.
