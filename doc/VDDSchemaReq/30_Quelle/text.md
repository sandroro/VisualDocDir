# Quelltext

```
# VisualDocDir requirement meta schema (namespace prefix: req)
# dd: see doc/VDDReq, requirement SCH-001
# Documentation comments (##) must directly precede an element pattern,
# so the & operator stands at the end of the previous line.
namespace req = "urn:visualdocdir:schema:requirement"

item.meta.content &= req

req =
  ## Bearbeitungsstand der Anforderung, von „draft“ (Entwurf) bis „verified“ (nachgewiesen erfüllt).
  element req:status {
    string "draft" | string "proposed" | string "approved" | string "implemented"
  | string "verified" | string "rejected" | string "obsolete"
  }? &
  ## Verbindlichkeit nach MoSCoW: muss, soll, kann, wird nicht umgesetzt.
  element req:priority { string "must" | string "should" | string "could" | string "wont" }? &
  ## Nachweisverfahren: Inspektion, Analyse, Vorführung oder Test.
  element req:verification {
    string "inspection" | string "analysis" | string "demonstration" | string "test"
  }? &
  ## Art der Anforderung.
  element req:category {
    string "functional" | string "non-functional" | string "interface" | string "constraint"
  }? &
  ## Begründung der Anforderung (freier Text).
  element req:rationale { text }? &
  ## Version oder Ausbaustufe, in der die Anforderung umgesetzt wird.
  element req:release { text }?
```
