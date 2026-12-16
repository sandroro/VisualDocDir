# Maintained by VisualDocDir: imports as DocDir documents (IMP-005).
#
# A Jira import consists of
#   - the gathered data: <issue id>.json files written by DocDir's
#     `gather-jira` plus inputs.json ({ url, jql }), stored as flake input
#     (data branch by default, or local and overridden at build time), and
#   - the document frame in the repository (name.txt, text.md.in,
#     @origin/meta.json.in), filled by DocDir's mergeIssues stage.
{ dd, lib, wrapDir, extraStages ? (old: old) }:
{
  jira = { name, src, data, chunkSize ? 200 }:
    let
      inputs = builtins.fromJSON (builtins.readFile (data + "/inputs.json"));
      files = builtins.filter (f: f != "inputs.json" && lib.hasSuffix ".json" f)
        (builtins.attrNames (builtins.readDir data));
      chunks = dd.jira.chunkDirs inputs.jql inputs.url data (dd.jira.splitIntoChunks chunkSize files);
      # DocDir's Jira overlay replaces the stage list by its store stages;
      # keep the usual outputs (full, html, pdf, …) after them.
      jiraStages = old:
        let new = dd.jira.pipelineOverlay inputs chunks old;
        in new // { stages = new.stages ++ builtins.filter (s: !(builtins.elem s new.stages)) old.stages; };
    in
    dd.pipeline.env {
      dname = name;
      src = wrapDir src;
      # Jira fields in the meta data (jira:status, jira:priority, …).
      schemas = [ (dd.json2rnc "jira" dd.import-jira.ddMetaJson) ];
      pipelineOverlays = [ jiraStages extraStages ];
    };

  # DOORS module gathered by DocDir's gather-doors (usually its gather
  # service, pushing to a data/* branch). DocDir's import-doors creates the
  # whole document; `module` is the module's directory in the data.
  # `workdir` (the converted WorkingDir) is shown read only by VisualDocDir.
  # `metaAttr`: further DOORS attributes for the meta data, { <namespace> = [ "<attribute>" … ]; }.
  doors = { name, data, module ? "", metaAttr ? null, schemas ? [ ] }:
    let
      # import-doors writes kdm:* (document data) and the metaAttr namespaces
      # into the meta data but does not declare them; the root declares them.
      namespaces = [ "kdm" ] ++ (if metaAttr == null then [ ] else builtins.attrNames metaAttr);
      xmlAttrs = builtins.toFile "default.xml.attrs.do" (lib.concatMapStrings
        (ns: "echo 'xmlns:${ns}=\"http://docdir.esg-gmbh.de/${ns}\"'\n")
        namespaces);
      workdir = dd.import-doors.mkDerivation {
        dname = name;
        src = if module == "" then data else data + "/${module}";
        DOORS_META = if metaAttr == null then "" else builtins.toFile "doors-meta.json" (builtins.toJSON metaAttr);
        postInstall = "cp ${xmlAttrs} $out/default.xml.attrs.do";
      };
    in
    dd.pipeline.env {
      dname = name;
      src = workdir;
      inherit schemas;
      pipelineOverlays = [ extraStages ];
      passthru = { inherit workdir; };
    };
}
