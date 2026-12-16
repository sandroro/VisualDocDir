# Quelltext

```
namespace glo = "http://docdir.esg-gmbh.de/glossary"

item.meta.content &= glo

glo =
  element glo:abbr { text }?
& element glo:term { text }?
& element glo:desc { text }?
```
