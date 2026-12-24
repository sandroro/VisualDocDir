Es muss ein Docker-Image bereitgestellt werden, das Nix, DocDir und alle Abhängigkeiten der Pipeline vorinstalliert enthält und offline (Import über `docker load`) betrieben werden kann.
Ist das DocDir-Image der unterstützten Version lokal vorhanden und passt es zur Collection, müssen Builds es ohne weitere Einstellung verwenden; das Build-Protokoll nennt das Image.
