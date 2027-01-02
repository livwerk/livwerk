<!-- import; flags; commands line; options of the command -->
# Command line

<file>: script, folder, package, zip, or - for standard input.

livwerk run <file> [--out dir] [--var name=value]   build
livwerk ask <file> [question]     issues, or: list | bounds cup | distance cup table | sweep crane
livwerk inspect <file> [piece] --out x.png   close-up; <part file> --describe lists parameters and slots
livwerk pick <picture.png> x y    piece and source line at a pixel
livwerk vary <file> h=2,3,4 --out dir   compare values in one picture
livwerk tune <file> name=value    write a parameter's default into the source
livwerk diff <file> [step]        what changed; --allow "Gift.Bow.*" fails on other changes
livwerk steps <file>              history; back <file> <n | good> restores the source
livwerk report <file>             triangles, draw calls, hidden faces
livwerk export <file> --target web | mobile | print | blender | unity [--out dir]
livwerk extract <file> <piece> --name new-name --out parts   turn a piece into a part
livwerk search | add | update | registry   parts from GitHub; details: livwerk add --help
livwerk pack <file>  |  lock [package]  |  fit <file> --ref photo
livwerk call <command> key=value key:=JSON   one low-level command
livwerk types --out livwerk.d.ts  all declarations, about 75,000 tokens; prefer help <name>

fit and extract need the standalone CLI.
Exit codes: 0 done, 1 error, 3 a check called by the script failed.

## run: speed, pictures, budget
<!-- run; faster preview; draft -->

livwerk run <file> [--out dir] [--var name=value]
--draft          coarse and fast
--preview        one quick picture, no check
--live           keep the process warm; livwerk stop ends it
--render none | <style>   --no-sheet   --no-check   --no-cache
--model          write model.glb for a film too; without it a film writes only the video
--pack           smaller model.glb: quantized, meshopt (Blender cannot read it)
--views iso,front   --cell 512
--budget web | tris=50000,file=8MB   --detail low   --fmesh
--parts dir   --assets dir   more search folders
--trust          lift the limits on foreign code

## inspect: views, sections, close-ups
<!-- close-up from the shell -->

livwerk inspect <file> [piece] --out x.png
--show persp,explode,depth,normal,wire,zebra
--section y=1.5   --from az30el20   --diff 3
--focus name --views 4   --smallest 5   --contacts   --closeups 0

## output: --json, --quiet, --trace
<!-- trace; json output; quiet -->

default   one line of totals, main issues, file paths
--json    one final JSON summary on standard output; script logs go to standard error
--quiet   only problems
--trace   every low-level command and its result, on standard error; long
