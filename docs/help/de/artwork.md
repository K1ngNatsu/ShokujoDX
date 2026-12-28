---
id: artwork
title: Vektorgrafik und Formen
group: design
keywords: parallele linien, position des rands, innen, außen, mittig, vektor, grafik, svg, pdf, ai, emf, wmf, eps, dxf, plt, hpgl, cgm, svgz, farbverlauf, verlauf, gerader verlauf, runder verlauf, importieren, grafik zeichnen, umwandeln, zu füllung, zu satin, zu umriss, zu vektor, umrisse erkennen, formen, verschmelzen, schnittmenge, ausschließen, kombinieren, vorne minus hinten, hinten minus vorne, abflachen, teilen, überlappungen entfernen, verknüpfung lösen, verknüpft, originale behalten, überlappung, randkontur, konturen, umrisse, rand hinzufügen, umrisse exportieren, schneideplotter, Mittellinie
---
# Vektorgrafik und Formen

Vektorgrafik sind Formen ohne Stiche. Sie zeigt sich auf der
Arbeitsfläche, aber sie stickt nichts, und Maschinendateien lassen sie
weg. Sie benutzen sie als Vorlage, oder Sie wandeln sie in Stickerei um.

## Grafik importieren

Klicken Sie auf **Grafik > Importieren > Importieren** und wählen Sie eine
Datei: SVG, SVGZ, PDF, AI, EPS, PostScript, DXF, PLT (HPGL), CGM, EMF oder
WMF. Das Programm fragt, was Sie damit tun möchten:

- **Stickobjekte**: Die Pfade werden sofort zu Füllungen und Linien mit
  Stichen.
- **Grafik ohne Stiche**: Die Pfade werden zu Vektorgrafik. Wandeln Sie sie
  später um.
- **Nur Linien**: Der Umriss jeder Form und jeder Strich wird zu einer
  Steppstichlinie.
- Bei einer DXF-Zeichnung macht **Eine Skizze** daraus eine
  [Skizze](sketch) mit Maßen.
- Bei einer Maschinendatei fügt **In dieses Design einfügen** ihre Stiche
  als Stichobjekte hinzu, und **Als Design öffnen** öffnet sie in einem
  eigenen Tab.

Das Programm liest EPS- und PostScript-Dateien selbst, auch AI-Dateien der
alten Art (bevor AI-Dateien ein PDF enthielten): Ein anderes Programm ist
nicht nötig. Text und Bilder in diesen Dateien werden nicht importiert:
Wandeln Sie Text in Umrisse um, bevor Sie die Datei speichern. Eine
CDR-Datei hat keine öffentliche Beschreibung, darum kann das Programm sie
nicht lesen: Speichern Sie die Datei in dem Programm, das sie gemacht hat,
als SVG, PDF oder EPS.

Eine DXF-Datei und eine PLT-Datei haben Linien und keine Flächen. Linien,
die sich an ihren Enden treffen, werden zu einer Form. Die Größe kommt aus
der Einheit der Zeichnung; nennt die Datei ihre Einheit nicht, sagt eine
Meldung, welche Größe das Programm benutzt hat. Text in diesen Dateien wird
nicht importiert.

Sie können eine SVG- oder PDF-Datei auch auf das Fenster ziehen. Eine
SVG-Datei von Ink/Stitch öffnet sich als neues Design mit ihren
Einstellungen (siehe [Dateiformate](file-formats)).

## Grafik zeichnen

Schalten Sie **Grafik > Grafik zeichnen** ein. Die Zeichenwerkzeuge
(Füllform, Linie, Freihand, Rechteck, Ellipse, Stern) erstellen dann
Vektorgrafik statt Stickobjekten. Schalten Sie es aus, um wieder Stickerei
zu zeichnen.

In den Objekteigenschaften hat ein Vektor eine **Füllung** und einen
**Umriss**. Die Füllung kann **Einfarbig**, **Gerade** (ein Verlauf entlang
einer Linie) oder **Rund** (ein Verlauf von der Mitte zum Rand) sein. Für
einen Verlauf gilt:

- Jede Farbe hat einen Platz von 0 % bis 100 %. **Farbe hinzufügen** setzt
  eine weitere in die breiteste Lücke, und × entfernt eine. Ein Verlauf hat
  höchstens 16 Farben.
- **Winkel** ist die Richtung eines geraden Verlaufs. **Umkehren** dreht die
  Reihenfolge der Farben um. **An Form anpassen** legt den Verlauf wieder
  über die ganze Form.

**Vektoren** zeigt oder verbirgt die Grafik. **Vektoren abdunkeln** zeigt
sie blass, damit die Stiche hervortreten.

## Umwandeln

Wählen Sie Vektoren aus, dann:

- **Zu Füllung**: Jede geschlossene Form wird zu einer Füllung, mit ihren
  Löchern.
- **Zu Satin**: Jede geschlossene Form wird zu einem Satin. Eine lange Form
  bekommt eine drehende Säule entlang ihrer Mitte, und der Ring eines O
  bekommt eine Ringsäule. Eine Form aus mehreren Strichen (ein Band mit
  einer Schleife, ein Strich mit einem Haken) bekommt eine Säule für jeden
  Strich, in einer Reihenfolge mit wenigen Fadenschnitten. Andere Formen
  bekommen eine Füllung mit der Stichart Satin. Kein Stich geht aus der Form hinaus oder über einen
  anderen Teil von ihr. Eine Linie wird zu einer Satinsäule entlang der
  Linie. Wenn es länger als einen Moment dauert, zeigt ein Fenster den
  Fortschritt, mit einer Schaltfläche **Stopp**, die die Objekte so lässt,
  wie sie sind.
- **Zu Umriss**: Alle Pfade werden zu einer Steppstichlinie.

**Zu Füllung** macht aus einem geraden Verlauf eine Füllung für jede Farbe,
in einer Gruppe; bei mehr als 6 Farben nimmt es die 6, die am meisten zeigen. Die Reihen jeder Füllung liegen dichter, wo ihre Farbe stark
ist, und offener, wo sie in die nächste Farbe übergeht, so mischen sich die
Fäden. Ein runder Verlauf wird zu einer Füllung in seiner mittleren Farbe,
ebenso bei Zu Satin und Zu Umriss; eine Meldung sagt es Ihnen.

Die drei Befehle machen auch eine Füllung, eine Satinsäule oder eine
Linie neu aus ihrer Form, als eine andere Art. Das neue Objekt bekommt
den Faden und den Platz in der Stickreihenfolge des alten Objekts und die
aktuellen Einstellungen seiner Art:

- **Zu Satin** mit Füllungen: Jede Füllung wird zu einer Satinsäule, wie
  eine geschlossene Form. Ein Ring wird zu einer Ringsäule, mit ihren
  Stichen quer über den Ring von Rand zu Rand. Eine Füllung, die keine
  Satinsäule gut stickt, bleibt, wie sie ist. Die Stichart Satin einer Füllung
  stickt alle ihre Stiche in einem Winkel: In den Objekteigenschaften hat
  eine Füllung mit dieser Stichart auch eine Schaltfläche **Zu Satin**.
- **Zu Füllung** mit Satinsäulen und Linien: eine Füllung der Form.
- **Zu Umriss** mit Füllungen und Satinsäulen: eine Steppstichlinie um
  die Form.

Andere Befehle des Bereichs:

- **Zu Vektor**: Die ausgewählten Stickobjekte werden zu Vektorgrafik
  (ihre Umrisse, keine Stiche).
- **Zu Mittellinie**: Jede Satinsäule und jede Linie, die als Säule stickt,
  wird zu einer Steppstichlinie entlang ihrer Mitte.
- **Objekte erkennen**: Stichobjekte aus einer Maschinendatei werden zu
  Steppstichobjekten, Satinsäulen und Füllungen mit den Einstellungen, die
  ihre Stiche zeigen (Abstand, Winkel, Stichlänge, Unterlage). Ein Fenster
  zeigt die Stiche der Datei und die Objekte nebeneinander, mit der Zahl
  der Stiche. Jeder Stich hat die Farbe der Objektart, zu der er wird
  (blau Steppstich, orange Satin, grün Füllung, grau Stiche), so sehen Sie
  die Bereiche der Datei, bevor Sie übernehmen. Rot zeigt die Stellen, an
  denen die beiden verschieden sind. Entfernen Sie in der Liste den Haken
  eines Objekts, damit seine Stiche bleiben, wie sie sind. **Objekte
  erstellen** macht die Änderung; ein Rückgängig nimmt sie zurück. Das
  Kontextmenü eines Stichobjekts hat diesen Befehl auch. Öffnen Sie
  **Grenzen**, um festzulegen, wo Satin, Füllung und Linie enden: der
  breiteste Satin (ein breiterer wird eine Füllung), der längste Stich,
  der Abstand und der Winkel der Füllreihen, die kürzeste Linie und die
  Mindestzahl der Stiche eines Objekts. Bild, Liste und Zahlen folgen
  jeder Änderung. **Standardwerte** setzt sie zurück. Das Programm behält
  Ihre Grenzen. Um es bei jeder
  Maschinendatei zu tun, die Sie öffnen, wählen Sie in den Optionen
  **Objekte beim Öffnen einer Datei erkennen**. Mit **Umrisse…** öffnen
  Sie die Umrisse desselben Designs (eine Vektordatei, die das andere
  Programm gespeichert hat). Die Umrisse kommen nach ihrer Größe auf die
  Stiche; passen sie nicht, klicken Sie **An zwei Punkten ausrichten**,
  dann einen Punkt der Umrisse und denselben Punkt der Stiche, zweimal.
  Jeder Umriss erhält die Art und die Einstellungen der Stiche darin, so
  haben die Objekte die Formen des Designs.
- **Umrisse erkennen**: Stichobjekte (aus einer Maschinendatei oder einem
  Fotostich) werden zu Füllungen der Fläche, die ihre Stiche bedecken,
  damit Sie sie skalieren können und sie ihre Dichte behalten.
- **Schrift aus Formen**: Die ausgewählten Formen eines Textes werden zu
  einer Schrift (siehe [Schrift aus Formen](lettering-from-shapes)).

![Das Logo in Stichen](vector-stitches)

## Formen

Formoperationen erstellen neue Formen aus zwei oder mehr ausgewählten
Formen (Vektoren, Füllungen, Applikationen und anderen Objekten mit einer
Fläche). Die vordere Form ist die, die zuletzt gestickt wird.

| Befehl | Ergebnis |
|---|---|
| Verschmelzen | Eine Form aus allen ausgewählten Formen. |
| Schnittmenge | Nur die Fläche, die alle ausgewählten Formen bedecken. |
| Ausschließen | Die Flächen, die die Formen nicht gemeinsam haben. |
| Kombinieren | Ein Objekt aus den ausgewählten Vektoren oder aus den ausgewählten Applikationsobjekten. |
| Vorne minus hinten | Die vordere Form, aus der die anderen ausgeschnitten sind. |
| Hinten minus vorne | Die hintere Form, aus der die anderen ausgeschnitten sind. |
| Abflachen | Jede Form ohne die Teile, die die Formen davor verdecken, damit nichts doppelt gestickt wird. |
| Teilen | Die Formen werden dort in Stücke geschnitten, wo sie sich überlappen; jede Überlappung geht an die vordere Form. |
| Überlappungen entfernen | Die ausgewählten Formen werden aus den Objekten darunter ausgeschnitten. |

Die Optionen des Bereichs:

- **Originale behalten**: Die ausgewählten Objekte bleiben; das Ergebnis
  kommt danach.
- **Verknüpft lassen**: Abflachen, Teilen und Überlappungen entfernen
  schneiden neu, wenn sich ihre Objekte bewegen und wenn ein schneidendes
  Objekt seine Form ändert (zum Beispiel mit Umformen). **Verknüpfung
  lösen** beendet die Verknüpfungen der Auswahl; die Objekte bleiben, wie
  sie sind.
- **Überlappung**: wie weit ein geschnittenes Stück unter die Form geht,
  die es geschnitten hat, damit zwischen den Stücken kein Stoff zu sehen
  ist. Überlappungen entfernen und das Messer benutzen sie auch.

Schriftzüge bleiben in Abflachen und Überlappungen entfernen
Schriftzüge. Ein Schriftzug davor schneidet die Objekte darunter mit
seinen Buchstaben aus. Ein Schriftzug unter anderen Objekten erhält eine
Aussparung: Seine Stiche lassen die Fläche der Objekte davor aus, und
Text, Schriftart und Buchstaben bleiben änderbar. Die anderen Befehle
von Formen benutzen keine Schriftzüge.

## Verknüpfter Rand

**Verknüpft** im Fenster **Grafik > Ränder und Konturen > Rand** fügt
einen Rand um die ausgewählten Objekte hinzu, eine Lücke um sie herum oder
beides, ausgeschnitten aus den Objekten darunter. In der Lücke ist der
Stoff zu sehen.

- **Randbreite**, der **Stich** (eine Säulenart, ein Steppstich oder ein
  dreifacher Steppstich) und das **Garn**.
- **Position des Rands**: wo der Rand auf der Kante der Objekte sitzt.
  **Außerhalb der Linie**: Der Rand geht um die Objekte herum und bedeckt
  nur ein wenig ihrer Kante (eine Säule geht 0,4 mm darüber, damit kein
  Stoff zu sehen ist). **Mittig auf der Linie**: Die Mitte des Rands ist
  auf der Kante. **Innerhalb der Linie**: Der Rand bedeckt die Kante der
  Objekte, und das Design wird nicht größer.
- **Stickreihenfolge**: **Objekte, dann Rand** oder **Rand, dann
  Objekte**.
- **Lückenbreite**: der Raum um den Rand (oder um die Objekte, ohne Rand),
  in dem der Stoff zu sehen ist.

Ein Säulenrand behält seine Breite rundherum. Seine Kanten bleiben im
gleichen Abstand von der Kante der Objekte, auch an kleinen Stufen und
engen Kurven (die Kante einer Form, die aus einem Bild nachgezeichnet
wurde). Die Stiche beginnen schon ein Stück vor einer Ecke zu drehen und
drehen sich nach und nach, sodass die Dichte um die Ecke fast gleich
bleibt. Eine Bucht, die schmaler als der Rand ist, wird gefüllt, und die
äußere Kante läuft dort zu einer Spitze zusammen.

Der Rand bleibt verknüpft: Er wird neu erstellt, wenn sich seine Objekte
bewegen oder ihre Form ändern (mit Umformen, oder mit einer Änderung der
Skizze eines Objekts aus einer Skizze). Ein Objekt aus einer Skizze bleibt
mit seiner Skizze verknüpft. Kommt ein anderes Objekt unter den Rand (Sie
verschieben es, ändern seine Form oder setzen es in der Stickreihenfolge
vor die umrandeten Objekte), schneidet der Rand es sofort. Ein Rand, den
Sie in der Stickreihenfolge verschieben, bleibt dort. Ändern Sie den Rand
im Fenster, während seine Objekte ausgewählt sind. **Rand entfernen**
bringt die geschnittenen Objekte zurück. Wenn Sie die umrandeten Objekte
löschen, verschwindet der Rand, und die geschnittenen Objekte kommen
zurück.

Die Objekte und ihr Rand sind eine Gruppe, darum wählt ein Klick alle aus.
Um die Stiche eines von ihnen zu ändern (zum Beispiel die Füllart),
doppelklicken Sie darauf, oder klicken Sie auf seine Schaltfläche unter
**Objekte der Gruppe** im Bereich Eigenschaften. Aufteilen und Verbinden
wirken nicht auf verknüpfte Objekte: Benutzen Sie zuerst **Grafik >
Verknüpfung lösen**.

## Konturen

**Grafik > Konturen** fügt Umrisse mit einem Abstand um die ausgewählten
Objekte herum (**Außen**) oder in ihnen (**Innen**) hinzu:

- **Entfernung** des ersten Umrisses, die Zahl der **Umrisse** und der
  **Abstand** zwischen ihnen.
- **Ecken**: **Rund**, **Spitz** oder **Ausschneiden**.
- **Erstellen**: eine **Linie**, einen **Vektor** oder einen Satin-**Rand**
  einer Breite.
- **Position des Rands** (für einen Rand): **Außerhalb der Linie** (weg
  von der Mitte der Objekte, damit ein Rand im Abstand 0 sie nicht
  bedeckt), **Mittig auf der Linie** oder **Innerhalb der Linie** (zur
  Mitte der Objekte hin). Außen und innen bleiben für Umrisse in den
  Objekten gleich.

Für einen Rand um Objekte benutzen Sie **Digitalisieren > Rand**: ein
einfacher Rand, ein Zierrand oder ein verknüpfter Rand. Siehe [Objekte
zeichnen](digitizing).

Mit mehr Objekten sagt **Objekte**, wie ihre Umrisse zusammenkommen:
**Zusammen** macht einen Umriss um die Objekte, die sich berühren,
**Getrennt** einen für jedes Objekt in seinem eigenen Garn, und
**Beschnitten** beendet den Umriss eines Objekts am Umriss eines Objekts, das
darüber liegt.

**Neben Linien** fügt offene Linien neben den gewählten Linien hinzu, links,
rechts oder auf beiden Seiten, in der Richtung der Linie. Sie enden, wo die
Linie endet. Wo eine Linie enger als der Abstand dreht, schneidet die neue
Linie die Ecke ab. Die Arbeitsfläche zeigt alle Linien, bevor Sie sie
hinzufügen.

## Umrisse exportieren

**Ausgabe > Umrisse exportieren** schreibt die Formen der Objekte in echter
Größe, für Vektorprogramme und Schneideplotter. Den Dateityp wählen Sie: SVG,
PDF, EPS, DXF oder EMF. SVG, PDF und EPS behalten die Verläufe. EMF hat die
mittlere Farbe eines Verlaufs. DXF hat nur die Linien, mit einer Ebene für
jede Farbe. Für
Applikationsteile benutzen Sie **Digitalisieren > Schneideplotter-Datei**.
