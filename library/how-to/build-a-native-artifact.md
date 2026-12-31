# Build a native artifact

> **Availability:** current. **Authority:** how-to.

A program build requires a resource-profile JSON file after the source path
and output directory. The profile is required even when you use the default
stack size. Omitting it prints:

```text
error[C0006]: ken native-build: missing <resource-profile.json> argument
```

For the profile fields and native runtime-support requirement, see
[`native-build`](../reference/toolchain/native-build.md).

A source without an executable `main` is refused:

```console
$ ken native-build catalog/packages/Core/Logic/Transport.ken.md target/native resource-profile.json
error[E0078]: ken native-build: program admission failed: MissingMain
```

Choose a source file with an executable `main` and provide the profile
argument. For a complete working build, including a library import, see
[Build and use a library](build-and-use-a-library.md).
