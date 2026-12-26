# Texts of the colors module (German). Keys as in en.ftl.

colors-module-title = Farben

## Types

colors-Scheme-name = { $title }
colors-Scheme-description = Farbschema
colors-Scheme-colorModel-oklch = OKLCH
colors-Scheme-derivation-srgb = sRGB
colors-BaseScheme-name = { $title }
colors-BaseScheme-description = Grundschema: ein Farbkreis, Abstufungsregeln, Papier und Textfarben
colors-SignalScheme-name = { $title }
colors-SignalScheme-description = Signalschema: die 16 Signalklassen mit Farbe und Icon
colors-Logo-name = Logo
colors-Logo-description = Logo eines Grundschemas
colors-Config-name = Farbschemata des Mandanten
colors-Config-description = Standardschema, erlaubte Alternativen, Signalschema und Kontrastschema des Mandanten
colors-Settings-name = Farbeinstellungen
colors-Settings-description = Schema, Modus und hoher Kontrast einer Person
colors-Settings-mode-system = Wie das Gerät
colors-Settings-mode-light = Hell
colors-Settings-mode-dark = Dunkel

## View

colors-schemes--label-_name = Farbschemata
colors-schemes--colors-BaseScheme-name = { $title }
    .fallback = { $title } ({ $key })
colors-schemes--colors-SignalScheme-name = { $title }
    .fallback = { $title } ({ $key })
colors-schemes--label-key = Schlüssel
colors-schemes--label-family = Familie
colors-schemes--label-title = Titel
colors-schemes--label-edition = Ausgabe
colors-schemes--label-builtin = Mitgeliefert
colors-schemes--label-length = Zahl der Farben
colors-schemes--label-clonedFrom = Geklont aus
colors-schemes--label-origin = Geklont aus (vor 0.16.0)
colors-schemes--label-logo = Logo
colors-schemes--label-file = Datei
colors-schemes--label-mediaType = Medientyp
colors-schemes--label-size = Größe

## Pages

colors-page-main = Farbschemata
colors-page-choice = Meine Farben
colors-page-tenant = Farbschemata des Mandanten

## Built-in schemes

scheme-standard-title = Standard
scheme-standard-summary = Kräftige, klare Farben; die Helligkeit läuft als Welle über den Kreis. Die Voreinstellung.
scheme-office-title = Büro
scheme-office-summary = Gedämpfte Farben mit wenig Buntheit und ruhigen Flächen.
scheme-contrast-title = Kontrast
scheme-contrast-summary = Größter Helligkeitsabstand über den Kreis; für Sehschwäche und helle Umgebungen.
scheme-duet-title = Zweiklang
scheme-duet-summary = Warme Töne auf der einen Seite des Kreises, kühle auf der anderen, als Kreis geschlossen.
scheme-vivid-title = Lebhaft
scheme-vivid-summary = Kräftige Arbeitsfarben, deren volle Töne hellen Text mit 4,5:1 tragen.
scheme-rubric-title = Rubrik
scheme-rubric-summary = Tiefe, gedeckte Drucktöne; ruhig und ernst.
scheme-signal-standard-title = Signal Standard
scheme-signal-standard-summary = Die 16 Signalklassen, jede mit eigenem Icon.

## Signal classes

signal-ok = OK
signal-ok-meaning = Vorgang gelungen, Prüfung bestanden
signal-done = Erledigt
signal-done-meaning = Abgeschlossen, nichts mehr offen
signal-approved = Freigegeben
signal-approved-meaning = Von einer Person freigegeben
signal-info = Info
signal-info-meaning = Neutrale Mitteilung, nichts zu tun
signal-new = Neu
signal-new-meaning = Neu oder ungelesen: seit dem letzten Blick hinzugekommen
signal-progress = In Arbeit
signal-progress-meaning = Läuft gerade, Ergebnis folgt
signal-warning = Warnung
signal-warning-meaning = Ein Fehler droht, Handeln empfohlen
signal-hint = Hinweis
signal-hint-meaning = Sollte beachtet werden, kein Fehler
signal-overdue = Überfällig
signal-overdue-meaning = Frist verstrichen
signal-error = Fehler
signal-error-meaning = Vorgang gescheitert, Handeln nötig
signal-critical = Kritisch
signal-critical-meaning = Gefahr für Daten oder Sicherheit, sofort handeln
signal-rejected = Abgelehnt
signal-rejected-meaning = Abgewiesen, nicht weiter verfolgt
signal-draft = Entwurf
signal-draft-meaning = Noch nicht gültig, änderbar
signal-waiting = Wartet
signal-waiting-meaning = Wartet auf etwas oder jemanden
signal-locked = Gesperrt
signal-locked-meaning = Eingefroren oder gesperrt, nicht änderbar
signal-neutral = Neutral
signal-neutral-meaning = Ohne Zustand oder archiviert

## Checks

check-text-contrast = Textkontrast
check-text-muted = Gedämpfter Text
check-text-disabled = Deaktivierter Text
check-surface-paper = Fläche gegen Papier
check-surface-selected = Auswahl gegen Fläche
check-border-contrast = Kontrast von Rand und Fokus
check-neighbor-step = Schritte zwischen benachbarten Farben
check-start-same = Gleiche Startnummer
check-start-near = Startnummern nah beieinander
check-start-distance = Abstand der Modulfarben
check-cvd-start = Modulfarben bei Farbsehschwäche
check-clip-base = Gekappte Grundfarbe
check-clip-shade = Gekappte Abstufung
check-clip-text = Gekapptes Papier oder gekappte Textfarbe
check-clip-signal = Gekappte Signalfarbe
check-signal-color = Signalfarbe gegen Papier
check-signal-text = Kontrast des Signaltexts
check-signal-distance = Abstand der Signalfarben
check-signal-cvd = Signalfarben bei Farbsehschwäche
check-clip-scale = Gekappte Stufe des Farbverlaufs
check-scale-color = Farbverlauf gegen Papier und eigene Fläche
check-scale-color-hint = Das lässt sich nur am Papier des Grundschemas beheben: Mach es in Hell heller oder in Dunkel dunkler. Das Signalschema kann die Helligkeit des Farbverlaufs nicht ändern.
check-scale-step = Abstand benachbarter Stufen des Farbverlaufs
check-scale-order = Helligkeitsfolge des Farbverlaufs

## Errors

error-builtin-readonly = Ein mitgeliefertes Schema lässt sich nicht ändern oder löschen, und ein eigenes Schema darf nicht die Merkmale eines mitgelieferten tragen (Feld { $field }).
error-builtin-readonly-hint = Klone das Schema und ändere die Kopie; lass in einem eigenen Schema builtin auf false, edition auf 0 und supersedes leer, und halte family gleich key.
error-builtin-readonly-delete-hint = Mitgelieferte Schemata bleiben im Mandanten. Soll eines nicht mehr angeboten werden, nimm jede Ausgabe seiner Familie aus den erlaubten Schemata in der Konfiguration des Farbmoduls; ist es dort Standard-, Signal- oder Kontrastschema, wähle ein anderes, ebenso dort, wo die Konfiguration eines anderen Moduls es als colorScheme nennt.
error-key = { $field } passt nicht zum Muster [a-z][a-z0-9-]* mit höchstens 64 Zeichen oder nicht zur Ausgabe.
error-key-hint = Wähle einen Schlüssel aus Kleinbuchstaben, Ziffern und Bindestrichen, der mit einem Buchstaben beginnt. Eine Kopie ohne angegebenen Schlüssel heißt nach der Familie ihrer Quelle; ist die zu lang, gib einen Schlüssel an.
error-length = Die Zahl der Farben liegt nicht zwischen 6 und 48 oder passt nicht zu den Einträgen des Kreises.
error-length-hint = Verwende 6 bis 48 Farben und setze die Länge auf ihre Zahl.
error-value-range = Der Wert von { $field } liegt außerhalb seines Bereichs.
error-value-range-hint = Berichtige { $field } so, dass der Wert im Bereich des Feldes liegt.
error-value-enum = Das Feld { $field } trägt einen unzulässigen Wert.
error-value-enum-hint = Verwende einen der Werte, die { $field } zulässt.
error-text-length = { $field } ist zu lang, oder der Titel ist leer.
error-text-length-hint = Kürze { $field }, oder gib dem Schema einen Titel.
error-rules = Die Abstufungsregeln sind nicht genau muchLighter, lighter, slightlyLighter, slightlyDarker, darker und muchDarker, je einmal, oder eine Art passt nicht zu ihrem Namen ({ $field }).
error-rules-hint = Behalte jede der sechs Abstufungsregeln einmal, mit der Art, die ihr Name sagt.
error-texts = Die Textfarben sind unvollständig oder doppelt, oder die Rolle „text“ oder „inverse“ ist auf „nach Regel“ gestellt statt auf einen festen Wert ({ $field }).
error-texts-hint = Gib jedem Modus die Rollen „text“, „inverse“, „muted“ und „disabled“ je einmal; nur „muted“ und „disabled“ dürfen der Regel folgen.
error-lock = Das Schloss von { $field } ist ohne die drei Dunkel-Werte gesetzt, oder Dunkel-Werte stehen ohne Schloss.
error-lock-hint = Setze das Schloss zusammen mit allen drei Dunkel-Werten, oder entferne beides.
error-signal-classes = Das Signalschema hat nicht genau die 16 Signalklassen.
error-signal-classes-hint = Behalte jede Klasse des geklonten Schemas; ändere nur Farben, Gruppen und Icons.
error-signal-icon-duplicate = Zwei Signalklassen haben dasselbe Icon ({ $field }).
error-signal-icon-duplicate-hint = Gib jeder Klasse ein eigenes Icon: Bei Farbsehschwäche unterscheidet das Icon die Klassen.
error-logo-type = Das Logo ist weder PNG noch SVG, oder sein Medientyp passt nicht zum Inhalt.
error-logo-type-hint = Lade eine PNG- oder SVG-Datei mit dem passenden Medientyp hoch.
error-logo-size = Das Logo ist größer als 256 KiB.
error-logo-size-hint = Lade eine kleinere Datei hoch.
error-logo-svg = Das SVG-Logo enthält etwas Unzulässiges, etwa ein Skript, einen Verweis nach außen oder ein nicht erlaubtes Element.
error-logo-svg-hint = Entferne aus dem Logo, was { $field } nennt; bei syntax ließ sich die Datei nicht als SVG lesen: Speichere sie erneut als SVG in UTF-8. Oder lade das Logo als PNG hoch.
error-in-use = Das Schema ist in einer Konfiguration gewählt ({ $field }) und lässt sich nicht löschen.
error-in-use-hint = Wähle dort für { $field } zuerst ein anderes Schema.
error-kind-fixed = Ein Schema behält seine Art ({ $field }): Aus einem Grundschema wird kein Signalschema und umgekehrt, und ein Schema, das eine Konfiguration als colorScheme nennt, bleibt ein Grundschema.
error-kind-fixed-hint = Klone ein Schema der Art, die du brauchst, oder lege eines an, und wähle dieses. Ist das Feld colorScheme, nennt eine Konfiguration dieses Schema noch: Wähle dort zuerst ein anderes; in einem Auftrag steht diese Änderung vor dem Lösen des Typs. Nennt es keine, kann das Modul nicht lesen, was ohne den Schematyp vom Objekt bleibt: Verknüpfe das Logo im selben Auftrag mit einem Schema des Mandanten, verschiebe das Objekt in den Raum colors oder lösche es.
error-config-scheme = Eine Konfiguration nennt ein Schema der falschen Art, oder ihr fehlt ein nötiges Schema ({ $field }).
error-config-scheme-hint = Wähle als Standard, als Alternativen und als Kontrastschema nur Grundschemata, als Signalschema ein Signalschema. In der Konfiguration eines anderen Moduls nennt colorScheme ein Grundschema oder bleibt leer. Nennt der Fehler ein Objekt (object), ist das die Konfiguration: Wähle dort im selben Auftrag ein anderes colorScheme.
error-config-room = Die Konfiguration dieses Moduls entsteht nur im Raum colors.
error-config-room-hint = Lege die Konfiguration im Raum colors an. Soll ein Objekt aus einem anderen Raum die Konfiguration werden, verschiebe es zuerst in den Raum colors.
error-not-allowed = Das gewählte Schema ist weder das Standardschema noch eine der erlaubten Alternativen.
error-not-allowed-hint = Wähle das Standardschema oder eine der erlaubten Alternativen.
error-scheme-unusable = Das gewählte Schema ist nicht verwendbar ({ $field }): Was darin gespeichert ist, verletzt eine Regel des Moduls oder ist für diese Version nicht lesbar, deshalb lassen sich keine Farben daraus berechnen.
error-scheme-unusable-hint = Repariere zuerst das Schema oder wähle ein anderes. Die Operation check nennt, was daran falsch ist; bei einem mitgelieferten Schema ist die neueste Ausgabe zu prüfen. Wer das Schema nicht ändern darf, wendet sich an einen Mandantenverwalter.
error-format = Das Schema hat ein Datenformat, das diese Version des Moduls nicht liest: ein neueres oder kein gültiges.
error-format-hint = Ein neueres Format braucht eine Version des Moduls, die es liest; ein Format unter 1 ist ungültig und muss im Schema berichtigt werden.
error-definition = Die Definition oder das gespeicherte Schema lässt sich nicht als Schema lesen (bei { $field }): kein JSON-Objekt, ein Feld fehlt, ist unbekannt oder hat einen Wert der falschen Art, oder das Objekt ist zugleich Grund- und Signalschema (type).
error-definition-hint = Prüfe { $field }: Eine Definition ist ein JSON-Objekt mit type und den Attributen eines Grund- oder Signalschemas, jedes Pflichtfeld einmal, jeder Wert in der Art seines Feldes und kein Feld, das der Typ nicht hat. Ein gespeichertes Objekt trägt nur einen der beiden Schema-Typen: Löse den anderen.
error-too-large = Die Eingabe ist zu groß ({ $field }).
error-too-large-hint = Sende eine kleinere Definition, weniger Module oder kürzere Modulnamen.
error-no-access = Die hier nötigen Farbschemata sind nicht lesbar.
error-no-access-hint = Bitte einen Mandantenverwalter um das Profil colors:reader. Nimmt die Operation ein Grundschema (base), hilft es auch, dort eines zu nennen, das du lesen darfst. Antwortet resolve so, kann das Konto des Moduls die mitgelieferten Schemata nicht lesen: Bitte einen Betreiber, sie in den Raum colors-builtin zurückzulegen oder wieder sichtbar zu machen.
error-unreadable = Die Änderung lässt sich nicht prüfen: Weder das Modul noch du können lesen, ob dieses Objekt ein Farbschema ist oder was es als solches enthält.
error-unreadable-hint = Es fehlt das Recht, colors:Scheme im Raum des Objekts zu lesen: Bitte einen Mandantenverwalter darum oder darum, das Objekt in den Raum colors zu verschieben, und wiederhole den Auftrag. Löst der Auftrag auch den Schematyp, schicke das Lösen in einem eigenen Auftrag.
error-unknown-operation = Das Modul hat keine Operation dieses Namens.
error-unknown-operation-hint = Kern und Modul sind uneins über die Operationen des Moduls: Melde das den Entwicklern des Moduls mit seiner Version.
error-lifecycle-event = Die Einrichtung des Moduls läuft nur, wenn das Modul aktiviert oder aktualisiert wird.
error-lifecycle-event-hint = Nichts zu tun: Der Kern führt die Einrichtung selbst aus.
error-kernel-answer = Eine Antwort des Kerns hatte nicht die Form, die das Modul erwartet.
error-kernel-answer-hint = Prüfe, ob der Kern mindestens die Version hat, die das Modul verlangt; sonst melde das den Entwicklern des Moduls mit beiden Versionen.
error-builtin-missing = Die Konfiguration des Mandanten lässt sich nicht anlegen: Im Raum colors-builtin lebt kein mitgeliefertes Schema für { $field }.
error-builtin-missing-hint = Ein Objekt in colors-builtin, das keine Ausgabe des Moduls ist, trägt den Schlüssel der neuesten Ausgabe für { $field }: Verschiebe es in einen anderen Raum, dann schließt die Einrichtung beim nächsten Start ab. In colors-builtin lässt es sich weder ändern noch löschen.
error-builtin-conflict = Die mitgelieferten Schemata des Mandanten widersprechen sich: Ein Schlüssel oder eine Ausgabe kommt doppelt vor, oder ein Schlüssel nennt nicht seine Familie und Ausgabe.
error-builtin-conflict-hint = Die Einrichtung schreibt in diesem Zustand nichts. Melde das den Entwicklern des Moduls mit dem Schlüssel aus params; das Objekt wurde von Hand durch ein Konto mit Rechten über die Profile des Moduls hinaus geändert.
error-params = Ein Parameter der Operation fehlt, hat die falsche Art oder nennt ein Objekt der falschen Art ({ $field }).
error-params-hint = Prüfe { $field }: scheme und source nennen ein Farbschema, base ein Grundschema, signal ein Signalschema, jeweils mit seiner Kennung; definition ist die Definition eines Schemas als JSON-Objekt; title ist Text, key und etag, wenn angegeben, ebenso; person ist true oder false; modules ist eine Liste aus name und start. Beim Hook validate setzt der Kern type, on, phase, id und changed: Dann passen Modul und Manifest nicht zusammen; melde das den Entwicklern des Moduls.
