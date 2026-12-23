Die CI muss täglich nach einem neuen Release von DocDir suchen und es als Pull-Request gegen `develop` vorschlagen, der Submodule, Flake, Lock neuer Collections, Schemas, unterstützten Commit und Action der CI gemeinsam anhebt.

Ein Release darf nur vorgeschlagen werden, wenn

- seine Version `vX.Y.Z` höher ist als die verwendete,
- sein Commit auf `main` von DocDir liegt und den bisherigen enthält,
- DocDir das Image zu diesem Tag erfolgreich veröffentlicht hat und das mindestens drei Tage her ist (von Hand ohne Wartezeit), und
- ein signierter Nachweis belegt, dass der Workflow `image` von DocDir das Image für diesen Tag und Commit gebaut hat.

Code der neuen Version darf dabei nicht ausgeführt werden. Der Job, der die Dateien ändert, darf keine Schreibrechte haben; der Job mit Schreibrechten muss Release und Änderung erneut prüfen und jede Abweichung ablehnen. Das Image muss über seinen Digest festgelegt sein. Der Pull-Request darf nie automatisch übernommen werden.
