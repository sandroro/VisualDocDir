# Quelltext

```
# dd:urn:uuid:7a0ccddb-9c20-4eeb-a8d8-d0a24180053d?rel=implement
#
# The bibliography is strongly influenced by bibtex,
# the meaning of any field values is used in the same way.
namespace bib = "http://docdir.esg-gmbh.de/bibliography"

item.meta.content &= bib

bib = empty

bib |=
  element bib:type { bib.attrs.common, string "article" }
& bib.author
& bib.journal
& bib.date
& bib.volume?
& bib.number?
& bib.pages?
& bib.note?

bib |=
  element bib:type { bib.attrs.common, string "book" }
& bib.author
& bib.publisher
& bib.date
& (bib.volume | bib.number)?
& bib.series?
& bib.address?
& bib.edition?
& bib.note?

bib |=
  element bib:type { bib.attrs.common, string "manual" }
& bib.author?
& bib.organization?
& bib.address?
& bib.edition?
& bib.date?
& bib.note?

bib |=
  element bib:type { bib.attrs.common, string "unpublished" }
& bib.author
& bib.note
& bib.date?

bib.address = element bib:address { bib.attrs.common, text }
bib.author = element bib:author { bib.attrs.common, text }
# the date is a combination of bibtex year and month
bib.date = element bib:date { bib.attrs.common, text }
bib.edition = element bib:edition { bib.attrs.common, text }
bib.institution = element bib:institution { bib.attrs.common, text }
bib.journal = element bib:journal { bib.attrs.common, text }
bib.note = element bib:note { bib.attrs.common, text }
bib.number = element bib:number { bib.attrs.common, text }
bib.organization = element bib:organization { bib.attrs.common, text }
bib.pages = element bib:pages { bib.attrs.common, text }
bib.publisher = element bib:publisher { bib.attrs.common, text }
bib.school = element bib:school { bib.attrs.common, text }
bib.series = element bib:series { bib.attrs.common, text }
bib.volume = element bib:volume { bib.attrs.common, text }

bib.attrs.common = empty
```
