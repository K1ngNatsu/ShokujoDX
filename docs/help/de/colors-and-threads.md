---
id: colors-and-threads
title: Farben und Garne
group: production
keywords: farbe, garn, garnkarte, marke, madeira, isacord, sulky, farbvariante, hintergrund, stofffarbe, palette, anpassen, farbe ändern, farbkreis, komplementär, rotieren, garn trennen, unbenutzte entfernen, karte importieren, gpl, csv, garnverbrauch, unterfaden, kosten, spule
---
# Farben und Garne

## Der Bereich Garne

**Farbe > Garne** zeigt den Bereich Garne.

- **Designgarne** listet die Garne des Designs auf. Klicken Sie auf die
  Farbe eines Garns, um sie zu ändern. Klicken Sie auf seinen Namen, um es
  zum Garn neuer Objekte zu machen.
- **Art** und **Stärke** gelten für das aktuelle Garn. Die Art (Polyester,
  Viskose, Baumwolle, Metallic, Wolle oder Acryl, nachtleuchtend) legt
  fest, wie das Garn in der 3D-Garnansicht das Licht annimmt; die Stiche
  bleiben gleich. Die Stärke ist die Nummer der Dicke des Garns: 40 ist
  die übliche Stärke, und eine höhere Nummer ist ein dünneres Garn. Die
  Ansichten zeigen ein dünneres oder ein dickeres Garn. Die Dichte der
  Objekte ist für ein Garn der Stärke 40: Für eine andere Stärke nennt
  ein Hinweis den Abstand, den Sie benutzen sollten.
- **Teil** ist das, was das aktuelle Garn stickt, zum Beispiel „Blätter“.
  Die Reihenfolge, das Arbeitsblatt und das Freigabeblatt zeigen den
  Namen. Er ist in allen Farbvarianten gleich.
- Um einem Objekt ein anderes Garn zu geben, wählen Sie das Objekt aus und
  klicken Sie auf das Garn. Oder klicken Sie auf die Farbe in den
  Objekteigenschaften oder im Bereich Reihenfolge: Es öffnet sich ein Feld
  mit den Garnen des Designs, einer Suche in Ihrer Garnkarte und einer
  freien Farbe. Das **+** hinter den Garnen öffnet dasselbe Feld, um ein
  Garn hinzuzufügen.
- **Garn hinzufügen** fügt ein Garn hinzu.
- **Unbenutzte entfernen** entfernt die Garne, die kein Objekt benutzt.
- **Farben rotieren**: Jedes benutzte Garn nimmt die Farbe des nächsten an.
  Wiederholen Sie es, um weitere Kombinationen zu probieren.
- **Garn trennen**: gibt der Auswahl ein eigenes Garn, damit sich ihre
  Farbe allein ändern kann.

## Garnkarten

Eine Garnkarte ist die Liste der Farben einer Garnmarke. Das Programm hat
die Karten von 75 Marken und Garnarten (Brother, Madeira, Isacord, Sulky,
Robison-Anton, Gunold, Marathon, Floriani und mehr).

- Wählen Sie eine Karte unter **Farbe > Garnkarte** oder im Bereich Garne.
- **Suchen** findet ein Garn nach seinem Namen oder seiner Nummer.
- Klicken Sie auf ein Garn der Karte, um dem aktuellen Garn seine Farbe,
  seine Art und seinen Namen zu geben. **Strg+Klick** fügt es als neues
  Garn hinzu. Eine Karte, deren Name die Art ihres Garns nennt (zum
  Beispiel Rayon oder Polyester), gibt diese Art; eine andere Karte gibt
  Polyester.
- **An Karte anpassen** gibt jedem benutzten Garn die nächstliegende Farbe
  der Karte.
- **Karte importieren** liest eine Karte aus einer GIMP-Palette (`.gpl`)
  oder einer CSV-Datei (`code,name,#rrggbb`). Die Karte bleibt für den
  nächsten Start. Gibt es schon eine Karte mit ihrem Namen, bekommt die
  neue eine Nummer, und Sie behalten beide.

Bild zu Design kann seine Farben aus der Karte nehmen: siehe [Bilder und
Bild zu Design](pictures).

### Ihre eigenen Garnkarten

**Farbe > Garnkarten** macht eine Karte aus den Garnen des Designs
(**Neu**) oder aus einer anderen Karte (**Kopieren**). In Ihrer Karte
können Sie den Namen, die Art, die Stärke und jedes Garn ändern und die
Garne des Designs hinzufügen. **Exportieren** schreibt eine Karte in eine
CSV-Datei (alle Werte) oder in eine GIMP-Palette (Namen, Codes und Farben).
Die Karten des Programms ändern sich nicht, und eine Änderung einer Karte
ändert die Garne eines Designs nicht.

## Farbvarianten

Eine Farbvariante ist ein Satz von Farben für das Design. Erstellen Sie
weitere Farbvarianten, um dasselbe Design in anderen Farben zu sticken,
zum Beispiel für Stoffe anderer Farben.

- **Neue Farbvariante** erstellt eine Kopie der aktuellen Farben, zum
  Ändern.
- **Aktuell** (Tab Farbe) oder ein Klick im Bereich Garne zeigt eine
  Farbvariante.
- **Farbvariante löschen** löscht die aktuelle Farbvariante. Die Pfeile im
  Bereich Garne ändern die Reihenfolge der Farbvarianten.
- Die Stofffarbe ist Teil der Farbvariante.

Exportieren und Design ausgeben schreiben die aktuelle Farbvariante.

## Die Stofffarbe

**Farbe > Stofffarbe** legt den **Hintergrund** fest: die Farbe des Stoffs
im Rahmen. Die Arbeitsfläche, die Garnansicht und die Bilder zeigen den
Stoff in dieser Farbe. **Kein Hintergrund** entfernt sie. Die 3D-Garnansicht
zeigt die Oberfläche des Stoffs des Designs (Rahmen > Stoff) in der Farbe.
**Zweite Farbe** (im Bereich Garne, unter **Hintergrund**) gibt dem Stoff
zwei Farben: die hellen Fäden eines Denims oder die zweite Faser eines
Melange-Stoffs. **Keine** gibt ihm wieder eine Farbe. **Ansicht > Stoff**
hat auch den **Hintergrund**, mit dem Befehl **Stoff**.

**Stoffbilder** (neben dem Hintergrund) legt ein Foto Ihres Stoffs hinter das
Design: **Bild hinzufügen…**, legen Sie die wirkliche Breite des Stoffs
auf dem Foto fest, und schalten Sie dafür **Hinter dem Design** ein. Es ist
in der Projektdatei, und jede Farbvariante kann ihr eigenes haben. Eine neue
Hintergrundfarbe ersetzt es, und **Kein Stoff hinter dem Design** bringt die Farbe
von vorher zurück.

## Der Farbkreis

Öffnen Sie **Farbkreis** im Bereich Garne. Er zeigt die Farben des Designs
auf einem Kreis. Klicken Sie auf einen Punkt, um ihn zum aktuellen Garn zu
machen. Unter dem Kreis sind Farben, die zum aktuellen Garn passen (die
Gegenfarbe, die Farben daneben und andere), als Garne der Karte. Klicken
Sie auf eine, um sie für das aktuelle Garn zu benutzen; Strg+Klick fügt
sie als neues Garn hinzu.

## Wie viel Garn ein Design braucht

Die **Designinfo** zeigt den Oberfaden jeder Farbe und den Unterfaden des
Designs. Das Arbeitsblatt zeigt sie auch. Die Zahlen sind eine Schätzung
aus den Stichen und der Dicke des Stoffs des Designs (Rahmen > Stoff). Die
Spannung, das Garn und der Stoff ändern sie.

Um die Kosten des Garns zu sehen, legen Sie in den **Optionen** die Länge
und den Preis einer Garnrolle und einer Unterfadenspule und die Währung
fest. Ein Preis von 0 zeigt keine Kosten.

Die Schätzung nimmt an, dass der Unterfaden auf 40 % der Rückseite einer
Satinsäule zu sehen ist. Zeigen Ihre Probestickereien einen anderen Teil,
stellen Sie **Unterfaden auf der Rückseite** für den Stoff (**Rahmen >
Stoff**) oder für die Maschine (**Rahmen > Maschineneinstellungen**) ein.
Der Wert des Stoffs kommt zuerst.

## Tipps

- Formate wie DST haben keine Farben. Die Maschine zeigt ihre eigenen
  Farben. **Design ausgeben** kann Garnfarbdateien neben die Maschinendatei
  schreiben. Siehe [Dateien und Ausgabe](files-and-output).
- Halten Sie die Objekte einer Farbe in der Stickreihenfolge zusammen,
  damit die Maschine das Garn seltener wechselt. Siehe [Anordnen und die
  Stickreihenfolge](arranging).
