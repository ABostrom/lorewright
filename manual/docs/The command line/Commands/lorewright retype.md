---
components: [command]
status: done
summary: "Add or drop traits"
area: "[[The command line]]"
usage: "lorewright retype [NOTE]"
group: change
writes: "yes"
in_app: "[[Details]]"
see_also:
  - "[[Traits]]"
  - "[[Add a trait to many notes]]"
---
# lorewright retype

Add or drop traits.

## Usage

%% help: start %%
```text
Add or drop traits

Usage: lorewright retype [OPTIONS] [NOTE]

Arguments:
  [NOTE]  

Options:
      --add <ADD>      
      --drop <DROP>    
      --where <WHERE>
```
%% help: end %%

## Examples

```
lorewright retype Ashwick --add landmark
lorewright retype --where 'feature && kind contains forest' --add region
```

## Notes

See [[Traits]], [[Add a trait to many notes]].
