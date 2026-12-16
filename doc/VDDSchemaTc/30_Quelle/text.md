# Quelltext

```
# VisualDocDir test case meta schema (namespace prefix: tc)
# dd: see doc/VDDReq, requirement SCH-002
# Documentation comments (##) must directly precede an element pattern,
# so the & operator stands at the end of the previous line.
namespace tc = "urn:visualdocdir:schema:testcase"

item.meta.content &= tc

tc =
  ## Bearbeitungsstand der Testfallbeschreibung.
  element tc:status { string "draft" | string "approved" | string "obsolete" }? &
  ## Teststufe: Modul-, Integrations-, System- oder Abnahmetest.
  element tc:level { string "unit" | string "integration" | string "system" | string "acceptance" }? &
  ## Manuell oder automatisiert ausgeführt.
  element tc:automation { string "manual" | string "automated" }? &
  ## Ergebnis der letzten Ausführung.
  element tc:result { string "open" | string "passed" | string "failed" | string "blocked" }?
```
