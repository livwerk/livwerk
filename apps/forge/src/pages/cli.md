# Command line

livwerk run <file | folder | package | zip> [--out dir] [--var name=value]   build; - reads a script from standard input
  --draft   coarse and fast      --preview   one quick picture, no check
  --render none | <style>   --no-sheet   --no-check   --no-cache   --views iso,front   --cell 512
  --budget web | tris=50000,file=8MB   --detail low   --fmesh
livwerk ask <file> [question]          problems, or: list | bounds cup | distance cup table | sweep crane
livwerk inspect <file> [piece] --out x.png
  --show persp,explode,depth,normal,wire,zebra   --section y=1.5   --from az30el20
  --focus name --views 4   --smallest 5   --contacts   --closeups 0   --diff 3
livwerk inspect <part file> --describe   parameters, presets and slots
livwerk pick <picture.png> x y         which piece and source line is at a pixel
livwerk vary <file> h=2,3,4 --out dir  compare values in one picture
livwerk tune <file> name=value         write a parameter's default into the source
livwerk diff <file> [step]             what changed; --allow "Gift.Bow.*" fails on other changes
livwerk steps <file> | back <file> <n | good>   history; restore the source
livwerk report <file>                  triangles, draw calls, hidden faces
livwerk export <file> --target web | mobile | print | blender | unity [--out dir]
livwerk extract <file> <piece> --name new-name --out parts   turn a piece into a part
livwerk search | add | registry        find parts and copy their source
livwerk pack <file>  |  lock [package]  |  fit <file> --ref photo
livwerk setup [claude] [codex] [cursor] [--global] [--dry-run] [--remove]   install this guide into an AI tool
livwerk mcp                            tools for AI clients over standard input and output
livwerk call <command> key=value key:=JSON      run one low-level command
livwerk types --out livwerk.d.ts       full TypeScript declarations, about 75,000 tokens; prefer help <name>

--json machine output, --quiet only problems, --parts and --assets more search folders, --live keep a process warm (livwerk stop ends it), --trust lift the limits on foreign code.
Exit codes: 0 done, 1 error, 3 a check called by the script failed.
fit, extract, --live and stop need the standalone CLI; the npm package has the rest.
