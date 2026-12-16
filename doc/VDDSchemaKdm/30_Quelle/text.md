# Quelltext

```
namespace kdm = "http://docdir.esg-gmbh.de/kdm"

item.meta.content &= kdm

kdm = empty

kdm |=
  element kdm:project {text}
& element kdm:author {text}
& element kdm:date {text}
& element kdm:issue { xsd:string { pattern = "((xx\.xx)|([0-9]{2}\.[0-9]{2}))?" } }
& element kdm:number {text}
& element kdm:approvalNr {text}?
& kdm.signature*

kdm.signature =
  element kdm:signature {
    element kdm:activity {text}?
  & element kdm:role {text}?
  & element kdm:org {text}?
  & element kdm:name {text}?
  }
```
