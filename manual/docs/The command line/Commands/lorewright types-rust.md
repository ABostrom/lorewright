---
components: [command]
status: done
summary: "Typed field access for Rust code that reads notes: writes a module with a function per field of every trait (character::father(&note)), so a field renamed in .types/ fails to compile where it is read"
area: "[[The command line]]"
usage: "lorewright types-rust"
group: build
writes: "yes"
see_also:
  - "[[Field types]]"
---
# lorewright types-rust

Typed field access for Rust code that reads notes: writes a module with a function per field of every trait (`character::father(&note)`), so a field renamed in .types/ fails to compile where it is read. Prints it, or writes it to --out.

## Usage

%% help: start %%
```text
Typed field access for Rust code that reads notes: writes a module with a function per field of every trait (`character::father(&note)`), so a field renamed in .types/ fails to compile where it is read. Prints it, or writes it to --out

Usage: lorewright types-rust [OPTIONS]

Options:
      --out <OUT>
```
%% help: end %%

## Examples

```
lorewright types-rust --out src/fields.rs
```

## Notes

See [[Field types]].
