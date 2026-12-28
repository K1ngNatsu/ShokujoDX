---
id: digitizing
title: Objekte zeichnen
group: design
keywords: formenbibliothek, herz, pfeil, abschnitte, eine seite, zeichnen, digitalisieren, linie, manuell, freihand, form, füllung, komplexe füllung, freie form, säule, satin, säule nach paaren, säule c, rechteck, abgerundetes rechteck, ellipse, stern, ring, drehend, kurve, ecke, rechtsklick, eigenschaftsleiste, umformen, knoten, griff, anfangspunkt, endpunkt, winkel, länge eingeben, umschalt, 15 grad, einrasten, mittelpunkt, mitte, kante, ausrichten, griff ziehen, richtungslinie, stichrichtung, loch, messer, ränder, knopflöcher, farbverläufe
---
# Objekte zeichnen

Die Werkzeuge des Tabs **Digitalisieren** zeichnen neue Objekte. Jedes
Werkzeug bleibt nach einem Objekt aktiv, damit Sie weiter zeichnen können.
Drücken Sie **Esc**, um aufzuhören. Auf einem Touchscreen wechselt das
Werkzeug nach jedem Objekt zurück zu **Auswählen**; die Linienwerkzeuge
bleiben an, bis Sie auf **Fertig** tippen (siehe
[Touchscreens](canvas)).

## Klicks und Tasten

- Ein **Linksklick** macht einen Eckpunkt.
- Ein **Rechtsklick** macht einen Kurvenpunkt: Die Linie geht weich durch
  ihn hindurch.
- **Eingabe** schließt das Objekt ab. Ein Klick auf den ersten Punkt
  schließt eine Form.
- **Rücktaste** entfernt den letzten Punkt. **Esc** bricht ab.
- Die Statuszeile sagt, was als Nächstes zu tun ist.
- Die Eigenschaftsleiste legt die Einstellungen neuer Objekte fest, zum
  Beispiel die Stichlänge oder die Säulenbreite. Diese Einstellungen sind
  die aktuellen Eigenschaften (siehe [Stoffe, Stile und
  Vorlagen](fabrics-and-styles)).
- Das Einrasten am Raster, an den Hilfslinien oder an anderen Objekten
  (Tab Ansicht) wirkt beim Zeichnen.

## Hilfe beim Zeichnen

- **Ziehen** Sie, um einen Kurvenpunkt mit einem Griff zu machen: Drücken
  Sie die Maustaste, wo der Punkt hinkommt, und bewegen Sie die Maus
  dorthin, wohin die Kurve geht. Ein kurzes Ziehen macht eine Ecke.
- Halten Sie **Umschalt**, damit die Linie vom letzten Punkt in Schritten
  von 15° bleibt.
- Die Länge und der Winkel vom letzten Punkt stehen am Zeiger. Der Winkel
  geht von rechts gegen den Uhrzeigersinn: 0° ist rechts, 90° ist oben.
- Geben Sie eine Länge ein und drücken Sie **Eingabe**: Der nächste Punkt
  kommt so weit in Richtung des Zeigers. Geben Sie eine Länge und einen
  Winkel ein, zum Beispiel `25<45`, für einen Punkt in diesem Winkel. Sie
  können Einheiten und Rechnungen eingeben, zum Beispiel `1 in` oder
  `12+3`. **Rücktaste** und **Esc** ändern zuerst den Text.
- Mit **Objekte fangen** rasten die Punkte an den Knoten, Mittelpunkten,
  Mitten und Kanten anderer Objekte ein (eine Marke mit ihrem Namen
  erscheint). Sie richten sich auch an den Punkten aus, die Sie gesetzt
  haben (eine gestrichelte Linie erscheint).

## Linien

- **Linie**: eine Steppstichlinie. Linksklick: Ecke; Rechtsklick:
  Kurvenpunkt; Eingabe: abschließen.
- **Einzelstiche**: Jeder Klick ist ein Einstichpunkt. Benutzen Sie es für
  wenige genaue Stiche, zum Beispiel einen Heftstich.
- **Freihand**: Ziehen Sie, um zu zeichnen. Das Programm glättet die Linie.
- **Intelligentes Zeichnen**: Ziehen Sie, um zu zeichnen. Ein Strich nahe
  einer Geraden, einem Rechteck, einem Dreieck, einem Kreis oder einer
  Ellipse wird zu dieser sauberen Form (eine waagrechte Linie oder ein
  waagrechtes Rechteck, wenn er fast waagrecht ist). Andere Striche
  bleiben, wie gezeichnet. [Strg+Z](key:Undo) nimmt die Form wieder heraus.
- **Linie mit Abschnitten**: eine Linie mit verschiedenen Stichen. Wählen Sie
  die Art für **Nächster Abschnitt** in der Eigenschaftsleiste, jederzeit
  beim Zeichnen: Steppstich, Dreifachstich, Satin, Zickzack, E-Stich oder
  keine Stiche. Die Abschnitte schließen an ihren Enden an und sind eine
  Gruppe.

Die Eigenschaftsleiste einer Linie hat die Art des Steppstichs
(**Steppstich**, **Rückstich**, **Stielstich**, **Skulpturstich**,
**Manuell**), den Bohnenstich (**1×** bis **9×**: wie oft jeder Stich
gestickt wird), die Stichlänge und den Durchgang: **Einmal**, **Vor und zurück** (vorwärts und
zurück), **Wiederholen** (zweimal), **Redwork** oder **Verzweigung** (alle
Linien des Objekts als ein Netz). Siehe [Sticharten](stitch-types).

## Füllungen

- **Füllform**: eine gefüllte Fläche (Tatami). Klicken Sie um die Fläche
  herum; Eingabe oder ein Klick auf den ersten Punkt schließt sie ab.
- **Füllung mit Löchern**: eine Fläche mit Löchern. Klicken Sie den Umriss,
  Eingabe; dann jedes Loch, Eingabe; dann noch einmal Eingabe zum
  Abschließen.
- **Freie Form**: Ziehen Sie um die Fläche herum. Das Programm glättet den
  Umriss.
- **Drehend**: eine Füllung, deren Stiche sich drehen. Klicken Sie den
  Umriss, Eingabe; dann klicken Sie Stichwinkellinien quer über die Form
  (je zwei Klicks); Eingabe. Mit nur einer Linie oder ohne Linie bekommen
  Sie eine Füllung mit geraden Reihen.
- **Intelligente Füllung**: Klicken Sie in eine Fläche, die Linien oder
  die Umrisse anderer Objekte rundum schließen. Die Fläche wird eine
  Füllung, mit Löchern für die Formen darin. Die Linien dürfen sich
  kreuzen; Lücken bis 0,3 mm schließen sich.

## Säulen

- **Säule**: eine Satinsäule. Klicken Sie die Punkte einer Seite und
  drücken Sie **Eingabe**; dann klicken Sie die Punkte der anderen Seite
  und drücken Sie **Eingabe**. Während Sie die zweite Seite zeichnen,
  füllt der Satin den Raum zwischen den zwei Seiten. Rechtsklick für
  Kurvenpunkte.
- **Säule nach Paaren**: Klicken Sie einen Punkt auf einer Seite, dann den
  passenden Punkt auf der anderen Seite, Paar für Paar. Jedes Paar legt
  dort die Richtung der Stiche fest. Eingabe: abschließen.
- **Säule mit fester Breite**: eine Säule fester Breite entlang einer Linie.
  Die Eigenschaftsleiste legt die Breite und die Ecken fest. Mit den Ecken
  **Gerade** oder **Überlappen** bekommen Sie eine Linie mit einer Breite,
  deren Ecken die Objekteigenschaften ändern können. Ist die
  **Seite der Linie** **Links** oder **Rechts**, dann ist die Linie, die Sie
  zeichnen, der Rand der Säule. Der Kreis am Zeiger zeigt die Breite.
- **Ring**: ein Satinring. Ziehen Sie von Ecke zu Ecke. Die
  Eigenschaftsleiste legt die Breite fest.

Säulen sticken sich am besten von etwa 1,5 mm bis 7 mm Breite. Breitere
Säulen bekommen zusätzliche Einstichpunkte (Objekteigenschaften > **Stiche
teilen über**), oder benutzen Sie eine Füllung.

## Formen

**Rechteck**, **Abger. Rechteck**, **Ellipse** und **Stern** zeichnen
gefüllte Formen. Ziehen Sie von Ecke zu Ecke. **Strg** macht gleiche Seiten
(ein Quadrat oder einen Kreis); **Alt** zeichnet von der Mitte aus. Die
Eigenschaftsleiste legt den Eckradius eines abgerundeten Rechtecks und die
Zahl der Zacken eines Sterns fest.

Die **Formenbibliothek** hat Herzen, Pfeile, Sterne, Blätter, Abzeichen und
mehr Formen. Wählen Sie im Fenster eine Form und was sie wird: eine
**Füllung**, eine **Linie**, eine **Säule** entlang ihres Umrisses oder
**Grafik**. Dann ziehen Sie einen Rahmen auf der Arbeitsfläche, oder klicken
Sie für die Standardgröße. **Strg** behält die Proportionen der Form.

## Verzieren

- **Rand**: einfache, dekorative oder verknüpfte Ränder (Satin,
  Steppstiche, Langettenstich, Kordel, Motive) um die Auswahl, oder um das
  ganze Design, wenn nichts ausgewählt ist.
- **Knopflöcher**: ein Knopfloch oder eine Reihe von Knopflöchern entlang
  der ausgewählten Linie. Legen Sie die Öffnung, die Breite der Raupen,
  den Spalt für den Schnitt, den Riegel und die Dichte fest. Schneiden Sie
  jede Öffnung zwischen den Raupen nach dem Sticken auf.
- **Farbverläufe**: zwei oder mehr Farben in einer Füllung oder
  Satinsäule. Jede Lage geht von dicht zu offen, damit sich die Farben
  mischen.

Siehe [Sticharten](stitch-types) für die Einstellungen.

## Applikation

![Applikation](sample:try-applique)

**Applikation** zeichnet den Umriss eines Stoffstücks. Klicken Sie den
Umriss, Eingabe; dann die Löcher, wenn es welche gibt; dann noch einmal
Eingabe. Das Programm stickt eine Platzierungslinie, hält an, stickt einen
Heftstich, hält an, damit Sie den Stoff zuschneiden können, und stickt
einen Abdecksatin. Siehe [Anleitung: eine Applikation](tutorial-applique).

**Mit Stoff füllen** macht aus einer Fläche zwischen Linien ein Stoffteil
einer Applikation: Klicken Sie hinein. Jeder Klick fügt der ausgewählten
Applikation ein Teil hinzu.

## Die Form ändern: Umformen

1. Wählen Sie das Objekt aus und klicken Sie auf **Umformen**
   (Digitalisieren > Auswählen). Oder klicken Sie mit der rechten
   Maustaste auf das Objekt (auf einem Touchscreen: halten Sie es
   gedrückt) und klicken Sie auf **Knoten bearbeiten**, oder klicken Sie in
   den Objekteigenschaften auf **Knoten bearbeiten**.
2. Ziehen Sie einen Knoten, um ihn zu verschieben. Quadrate sind Ecken;
   Kreise sind Kurvenknoten.
3. Ziehen Sie einen Griff, um eine Kurve zu ändern. **Alt** beim Ziehen
   macht eine Ecke. Doppelklicken Sie auf einen Knoten, um ihn zwischen
   Ecke und Kurve zu wechseln.
4. Doppelklicken Sie auf den Umriss, um einen Knoten hinzuzufügen.
   **Löschen** entfernt den ausgewählten Knoten. **B** (oder Rechtsklick >
   **An Knoten teilen**) teilt eine Linie am ausgewählten Knoten in zwei;
   eine geschlossene Linie öffnet sich dort.
5. Der grüne Punkt ist der Anfang des Objekts beim Sticken; der rote Punkt
   ist das Ende. Ziehen Sie sie, um sie zu verschieben.

Bei einem Schriftobjekt wählt Umformen einen Buchstaben aus: Verschieben,
drehen oder skalieren Sie ihn. Bei einem Stichobjekt (aus einer
Maschinendatei) verschiebt Umformen einzelne Einstichpunkte, fügt sie
hinzu und löscht sie.

**Mehrere Knoten zugleich.** Ziehen Sie von einer freien Stelle aus einen
Rahmen um die Knoten, um sie auszuwählen; mit **Umschalt** oder **Strg**
fügen der Rahmen und ein Klick Knoten hinzu. Ziehen Sie einen der
ausgewählten Knoten, um alle zu verschieben, oder nehmen Sie die
Pfeiltasten. **Entf** entfernt sie. Jedes davon ist ein Schritt für
Rückgängig. So verschieben oder löschen Sie auch eine Gruppe von
Einstichpunkten eines Stichobjekts.

## Stichwinkel, Löcher und Schnitte

Diese Werkzeuge sind in drei Bereichen des Menübands:

- **Winkel** (Stiche > Richtung): Klicken Sie zwei Punkte quer über eine
  Füllung oder einen Satin, um die Stichrichtung festzulegen.
- **Richtungslinie** (Stiche > Richtung): Klicken Sie Punkte einer Linie
  durch den ausgewählten Satin oder die Füllung, dann drücken Sie
  **Eingabe**. Die Stiche gehen quer zur Linie, darum drehen sie sich
  dort, wo sich die Linie dreht. Die Eigenschaftsleiste legt den Winkel
  der Stiche zur Linie fest (90°: rechtwinklig dazu). Eine Füllung mit der
  Stichart Satin behält die Linie: Die Objekteigenschaften ändern ihren
  Winkel oder entfernen sie. Bei einer anderen Füllung legt die Linie den
  Füllwinkel fest.
- **Loch hinzufügen** (Bearbeiten > Löcher und Umrisse): Zeichnen Sie ein
  Loch in die ausgewählte Füllung.
- **Messer** (Bearbeiten > Teilen und Verbinden): Schneiden Sie die
  ausgewählten Objekte entlang einer Linie. Klicken Sie zwei Punkte.

Siehe [Objekte ändern](editing) für alle Befehle zum Bearbeiten.
