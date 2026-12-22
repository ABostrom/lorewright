# {name}

A plugin for [Lorewright](https://github.com/ABostrom/lorewright).

```
rustup target add wasm32-wasip2         # once
cargo test
lorewright package install .            # build it and install it; again after a change
lorewright package pack . --out <dir>   # an archive and an index.json, to share it
```

When Lorewright says it was built for another version of the plugin interface, `cargo update` brings the
kit up to date; then install it again.
