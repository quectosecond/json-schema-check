# Generated validators

If a schema is known when your program is built, json-schema-check can write
it out as a Rust module. The module gives the library's answers for that
schema, verdicts and errors alike; its verdict is compiled code rather than a
schema interpreted at run time.

## Writing one

**From the command line,** kept with your source:

```bash
json-schema-check --emit-rust=order --base-uri https://example.com/order.json \
    schema/order.json > src/order_schema.rs
```

`--base-uri` is the address the schema is known by; it appears in error
locations. It can be left out if the schema has an absolute `$id`. A path of
your machine is never written into the code. Documents the schema refers to
are given with `--ref FILE`.

**From a build script,** written again at every build:

```toml
[dependencies]
json-schema-check = { git = "https://github.com/quectosecond/json-schema-check", tag = "v0.1.0" }

[build-dependencies]
json-schema-check = { git = "https://github.com/quectosecond/json-schema-check", tag = "v0.1.0" }
```

```rust
// build.rs
use json_schema_check::{codegen::Generator, Registry};

fn main() {
    println!("cargo::rerun-if-changed=schema/order.json");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let schema = std::fs::read("schema/order.json").unwrap();

    let mut reg = Registry::new();
    let root = reg.add("https://example.com/order.json", &schema).unwrap();
    let rust = Generator::new(&reg, root).module("order").emit().unwrap();
    std::fs::write(out.join("order_schema.rs"), rust).unwrap();
}
```

## Using it

```rust
mod order_schema {
    include!(concat!(env!("OUT_DIR"), "/order_schema.rs"));
}

fn main() {
    let order = order_schema::order::Validator::new(); // once
    let doc = json_schema_check::registry::parse(br#"{"id": 0}"#).unwrap();
    if !order.is_valid(doc.root()) {
        for e in order.validate(doc.root()).errors {
            println!("{}: {}", e.instance_location(), e.message());
        }
    }
}
```

With a module kept in your source, write `mod order_schema;` instead of the
`include!`. Either way json-schema-check stays an ordinary dependency: the
module calls it.

- **The errors come from the library.** `is_valid` runs the generated code.
  `validate` runs it too, and if the instance is invalid, it has the library
  report the errors. For that the module carries the schema's text, and
  compiles it once, the first time it is needed.
- **Three kinds of schema get no code of their own:** one with a
  `$dynamicRef` or `$recursiveRef` whose target is only known at run time; one
  that leads to a loop of `$ref`s that refer only to each other; and one whose
  own subschemas nest almost 4,096 deep. The module's `is_valid` then calls the
  library, and the comment at the top of the module says so, and why.

## A module fits one version

A module works only with the exact version of json-schema-check that wrote
it. With any other, the build stops with a message that says so. After an
update, write the modules again; a build script does that by itself.

## The compiler it needs

json-schema-check needs Rust 1.88 or later. The modules themselves use
nothing newer than 1.80, and compile in the 2018 edition and later.

## Large schemas

A large schema gives a large module, which takes time and memory to
compile. The command warns when a module is longer than 100,000 lines, which
may take minutes and gigabytes. For such a schema, consider the library.

## Debug builds

In a debug build, generated code is compiled without optimisation, like the
rest of your crate, and is much slower for it. Cargo can optimise a single
package, but not a single module. So put generated modules in a package of
their own, say `my-schemas`, and add this to the `Cargo.toml` at the root of
your workspace:

```toml
[profile.dev.package.my-schemas]
opt-level = 3

[profile.dev.package."*"] # and json-schema-check with the other dependencies
opt-level = 3
```

## The stack a thread needs

This holds for the library as much as for generated code: validation runs on
the thread that calls it, and a schema that refers to itself (a tree, a
comment with replies) uses more stack the deeper the instance is nested. The
depth is limited, to 4,096 subschemas inside each other, so the need is
limited too. An instance that takes evaluation deeper is reported invalid. (A
module can decide some of these without going so deep; it then gives the right
answer, valid, where the library refuses the instance, and so does the module
itself when asked for `format` annotations, which come from the library.)

The most we measured at that limit, on 37 recursive schemas, with rustc 1.98.1
on x86-64:

| build | `is_valid` | `validate` | with `format` annotations |
|---|---:|---:|---:|
| release | 1.6 MiB | 2.3 MiB | 2.6 MiB |
| debug | 15.8 MiB | 15.8 MiB | 19.9 MiB |

Generated code needed about as much as the library for the same call.

Threads that Rust's standard library starts have 2 MiB unless told
otherwise, which is not enough in every case; running out of stack ends the
whole program. For instances from strangers, checked against a schema that
refers to itself, give the thread 8 MiB, and 32 MiB in a debug build:

```rust
std::thread::Builder::new()
    .stack_size(8 << 20) // 8 MiB
    .spawn(|| { /* validate here */ })
    .unwrap();
```

`registry::parse` refuses instances nested more than 1,024 deep. You can
lower that limit instead, which lowers the need with it:
`registry::parse_with(bytes, &registry::parse_options().depth_limit(128))`.
The command runs on a thread large enough for any instance.

Memory is another matter: `validate` keeps every error with its place, so for
instances you do not trust, use `is_valid`, or limit their size and nesting
before you call `validate`
([what validating can cost](../SECURITY.md#what-validating-can-cost)).

## Terms of use

You may use the code json-schema-check writes for your schemas under any
terms you like; it carries none of ours. Two things are not ours to waive:

- Your program also contains json-schema-check itself, with its licence and
  the notices in
  [`THIRD-PARTY-NOTICES.md`](../THIRD-PARTY-NOTICES.md).
- If your schema refers to one of JSON Schema's own metaschemas, or you load
  one as a document, the module holds a part of it. Keep the metaschemas'
  BSD-3-Clause notice, which is in the same file, with that module.
